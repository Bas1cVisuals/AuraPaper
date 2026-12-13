use crate::config::WallpaperKind;
use crate::platform::thumb_cache_path;
use crate::platform::windows_backend::to_wide;
use anyhow::Result;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ImageBuffer, Rgba};
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Media::MediaFoundation::{
    IMFMediaType, IMFSourceReader, MFCreateMediaType, MFCreateSourceReaderFromURL,
    MFMediaType_Video, MFVideoFormat_RGB32, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
};
use windows_core::PROPVARIANT;

const THUMB_W: u32 = 320;
const THUMB_H: u32 = 180;

pub fn generate_thumbnail(source_path: &Path, kind: WallpaperKind) -> Option<PathBuf> {
    let out_path = thumb_cache_path(source_path)?;
    if out_path.exists() {
        return Some(out_path);
    }

    let res = match kind {
        WallpaperKind::Static => generate_image_thumb(source_path, &out_path),
        WallpaperKind::Video => generate_video_thumb(source_path, &out_path),
    };

    if res.is_ok() && out_path.exists() {
        Some(out_path)
    } else {
        None
    }
}

fn save_jpeg_thumb(img: image::DynamicImage, dst: &Path) -> Result<()> {
    let resized = img.resize_to_fill(THUMB_W, THUMB_H, FilterType::Triangle);
    let rgb = resized.to_rgb8();
    let mut file = std::fs::File::create(dst)?;
    let mut enc = JpegEncoder::new_with_quality(&mut file, 82);
    enc.encode_image(&rgb)?;
    Ok(())
}

fn generate_image_thumb(src: &Path, dst: &Path) -> Result<()> {
    let img = image::open(src)?;
    save_jpeg_thumb(img, dst)
}

fn generate_video_thumb(src: &Path, dst: &Path) -> Result<()> {
    unsafe {
        let wide = to_wide(&src.to_string_lossy());
        let reader: IMFSourceReader = MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()), None)?;

        let out_type: IMFMediaType = MFCreateMediaType()?;
        out_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        out_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        reader.SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &out_type)?;

        let pos = PROPVARIANT::from(10_000_000i64);
        let _ = reader.SetCurrentPosition(&windows::core::GUID::zeroed(), &pos);

        let actual_type =
            reader.GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)?;
        let packed = actual_type.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let width = (packed >> 32) as u32;
        let height = (packed & 0xFFFF_FFFF) as u32;
        if width == 0 || height == 0 {
            anyhow::bail!("Invalid video frame dimensions");
        }

        let stride_raw = actual_type
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .unwrap_or(width * 4) as i32;
        let top_down = stride_raw >= 0;
        let abs_stride = stride_raw.unsigned_abs() as usize;

        for _ in 0..8 {
            let mut flags = 0u32;
            let mut sample = None;
            reader.ReadSample(
                MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                0,
                None,
                Some(&mut flags),
                None,
                Some(&mut sample),
            )?;

            if let Some(sample) = sample {
                let buffer = sample.ConvertToContiguousBuffer()?;
                let mut ptr = std::ptr::null_mut();
                let mut cur_len = 0u32;
                buffer.Lock(&mut ptr, None, Some(&mut cur_len))?;

                let slice = std::slice::from_raw_parts(ptr, cur_len as usize);
                let mut rgba = vec![0u8; (width * height * 4) as usize];
                let row_bytes = (width * 4) as usize;
                let stride = abs_stride.max(row_bytes);

                for y in 0..height as usize {
                    let src_y = if top_down { y } else { (height as usize - 1) - y };
                    let src_off = src_y * stride;
                    if src_off + row_bytes > slice.len() {
                        break;
                    }
                    let src_row = &slice[src_off..src_off + row_bytes];
                    let dst_row = &mut rgba[y * row_bytes..(y + 1) * row_bytes];
                    for (s, d) in src_row
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(dst_row.as_chunks_mut::<4>().0.iter_mut())
                    {
                        d[0] = s[2];
                        d[1] = s[1];
                        d[2] = s[0];
                        d[3] = 255;
                    }
                }

                let _ = buffer.Unlock();

                if let Some(img) = ImageBuffer::<Rgba<u8>, _>::from_raw(width, height, rgba) {
                    return save_jpeg_thumb(image::DynamicImage::ImageRgba8(img), dst);
                }
            }
        }
    }

    anyhow::bail!("No video frame read for thumbnail")
}
