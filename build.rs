use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let ico_path = out_dir.join("aurapaper.ico");
    let rc_path = out_dir.join("aurapaper.rc");
    let res_path = out_dir.join("aurapaper.res");

    write_brand_ico(&ico_path);

    let rc_content = format!(
        r#"1 ICON "{}"
1 VERSIONINFO
FILEVERSION 0,1,0,0
PRODUCTVERSION 0,1,0,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Aura Paper"
      VALUE "FileDescription", "Aura Paper — Lightweight Live & Static Wallpaper Engine"
      VALUE "FileVersion", "0.1.0.0"
      VALUE "InternalName", "aurapaper"
      VALUE "OriginalFilename", "aurapaper.exe"
      VALUE "ProductName", "Aura Paper"
      VALUE "ProductVersion", "0.1.0.0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        ico_path.to_string_lossy().replace('\\', "\\\\")
    );
    fs::write(&rc_path, rc_content).expect("write rc file");

    let status = Command::new("rc.exe")
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg(&rc_path)
        .status();

    if let Ok(st) = status {
        if st.success() && res_path.exists() {
            println!("cargo:rustc-link-arg={}", res_path.display());
        }
    }
}

/// Renders a crisp RGBA emblem icon for Aura Paper:
/// Obsidian Black squircle + Deep Forest Green depth + Antique Gold geometric 'A' paper fold + Warm Ivory highlight.
fn render_emblem_bgra(size: u32) -> Vec<u8> {
    let mut bgra = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;

    for y in 0..size {
        for x in 0..size {
            let fx = (x as f32 + 0.5) / s;
            let fy = (y as f32 + 0.5) / s;

            // Squircle SDF
            let cx = (fx - 0.5).abs();
            let cy = (fy - 0.5).abs();
            let corner = 0.22;
            let dx = (cx - (0.5 - corner)).max(0.0);
            let dy = (cy - (0.5 - corner)).max(0.0);
            let dist = (dx * dx + dy * dy).sqrt() - corner;

            let aa = 1.5 / s;
            if dist > aa {
                continue;
            }
            let mask_alpha = ((aa - dist) / (2.0 * aa)).clamp(0.0, 1.0);

            // Base: Obsidian Black (#000000) to Deep Forest Green (#0F3D2E) diagonal luxury depth
            let grad = ((fx * 0.4 + fy * 0.85) - 0.2).clamp(0.0, 1.0);
            let mut r = 2.0 + grad * 13.0;
            let mut g = 4.0 + grad * 57.0;
            let mut b = 3.0 + grad * 43.0;

            // Subtle inner Antique Gold hairline border inside squircle
            let rim_dist = (dist + 0.055).abs();
            if rim_dist < 0.018 {
                let rim = 1.0 - (rim_dist / 0.018);
                r = r * (1.0 - rim * 0.7) + 201.0 * rim * 0.7;
                g = g * (1.0 - rim * 0.7) + 166.0 * rim * 0.7;
                b = b * (1.0 - rim * 0.7) + 70.0 * rim * 0.7;
            }

            // Geometric folded-paper 'A' monogram + aura horizon bar
            let ax = fx - 0.5;
            let ay = fy - 0.5;

            // Left leg & right leg of crisp 'A' chevron
            let top_y = -0.24;
            let bot_y = 0.23;
            let half_span = 0.22;
            let stroke = 0.048;

            if ay >= top_y - 0.02 && ay <= bot_y + 0.02 {
                let t = ((ay - top_y) / (bot_y - top_y)).clamp(0.0, 1.0);
                let leg_x = t * half_span;
                let d_left = (ax + leg_x).abs();
                let d_right = (ax - leg_x).abs();
                let d_leg = d_left.min(d_right);

                if d_leg < stroke {
                    let k = ((stroke - d_leg) / (stroke * 0.45)).clamp(0.0, 1.0);
                    // Left leg Warm Ivory (#F9F4ED), right leg Antique Gold (#C9A646) for folded dimension
                    let (tr, tg, tb) = if ax <= 0.0 {
                        (249.0, 244.0, 237.0)
                    } else {
                        (201.0, 166.0, 70.0)
                    };
                    r = r * (1.0 - k) + tr * k;
                    g = g * (1.0 - k) + tg * k;
                    b = b * (1.0 - k) + tb * k;
                }
            }

            // Gold crossbar / aura accent inside 'A'
            let bar_y = 0.085;
            if (ay - bar_y).abs() < 0.032 && ax.abs() < 0.135 {
                let k = ((0.032 - (ay - bar_y).abs()) / 0.016).clamp(0.0, 1.0);
                r = r * (1.0 - k) + 201.0 * k;
                g = g * (1.0 - k) + 166.0 * k;
                b = b * (1.0 - k) + 70.0 * k;
            }

            let idx = ((y * size + x) * 4) as usize;
            bgra[idx] = b.clamp(0.0, 255.0) as u8;
            bgra[idx + 1] = g.clamp(0.0, 255.0) as u8;
            bgra[idx + 2] = r.clamp(0.0, 255.0) as u8;
            bgra[idx + 3] = (mask_alpha * 255.0) as u8;
        }
    }
    bgra
}

fn write_brand_ico(path: &PathBuf) {
    let sizes = [16u32, 32, 48, 64];
    let mut images: Vec<(u32, Vec<u8>)> = Vec::new();

    for &sz in &sizes {
        let bgra = render_emblem_bgra(sz);
        let mut dib = Vec::new();

        // BITMAPINFOHEADER (40 bytes), height = sz * 2 (XOR + AND mask)
        dib.extend_from_slice(&40u32.to_le_bytes());
        dib.extend_from_slice(&(sz as i32).to_le_bytes());
        dib.extend_from_slice(&((sz * 2) as i32).to_le_bytes());
        dib.extend_from_slice(&1u16.to_le_bytes()); // planes
        dib.extend_from_slice(&32u16.to_le_bytes()); // bpp
        dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        dib.extend_from_slice(&(sz * sz * 4).to_le_bytes());
        dib.extend_from_slice(&0i32.to_le_bytes());
        dib.extend_from_slice(&0i32.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());

        // Bottom-up pixel rows for DIB
        let row_bytes = (sz * 4) as usize;
        for y in (0..sz as usize).rev() {
            dib.extend_from_slice(&bgra[y * row_bytes..(y + 1) * row_bytes]);
        }

        // 1-bpp AND mask (padded to 4-byte boundary per row)
        let mask_stride = (sz.div_ceil(32) * 4) as usize;
        dib.extend(std::iter::repeat_n(0u8, mask_stride * sz as usize));

        images.push((sz, dib));
    }

    let mut out = Vec::new();
    // ICONDIR header (6 bytes)
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // ICO type
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());

    let mut offset = 6 + images.len() * 16;
    for (sz, dib) in &images {
        let dim = if *sz >= 256 { 0u8 } else { *sz as u8 };
        out.push(dim);
        out.push(dim);
        out.push(0); // palette
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += dib.len();
    }

    for (_, dib) in &images {
        out.extend_from_slice(dib);
    }

    let mut f = fs::File::create(path).expect("create ico");
    f.write_all(&out).expect("write ico");
}
