use crate::config::{FitMode, WallpaperKind};
use crate::platform::{thumb_cache_path, MonitorInfo, PlatformEvent, TrayStateSnapshot};
use anyhow::{Context, Result};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use std::fs;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[derive(Debug, Clone, Copy)]
pub struct DesktopHost;

pub struct PlatformRuntime {
    _lock_path: PathBuf,
}

impl Drop for PlatformRuntime {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self._lock_path);
    }
}

pub fn init_platform() -> Option<PlatformRuntime> {
    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let lock_path = runtime_dir.join("aurapaper.lock");
    if lock_path.exists() {
        if let Ok(pid_str) = fs::read_to_string(&lock_path) {
            if let Ok(pid) = pid_str.trim().parse::<u32>() {
                if Path::new(&format!("/proc/{pid}")).exists() {
                    return None;
                }
            }
        }
    }
    let _ = fs::write(&lock_path, std::process::id().to_string());
    Some(PlatformRuntime {
        _lock_path: lock_path,
    })
}

pub fn init_worker_thread() {}
pub fn shutdown_worker_thread() {}
pub fn trim_memory() {}
pub fn set_window_titlebar_theme(_raw_hwnd: isize, _dark: bool) {}

fn cmd_exists(name: &str) -> bool {
    Command::new("which")
        .arg(name)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    // Wayland wlroots compositor outputs (Sway, Hyprland, Wayfire / Raspberry Pi OS)
    if std::env::var_os("WAYLAND_DISPLAY").is_some() && cmd_exists("wlr-randr") {
        if let Ok(out) = Command::new("wlr-randr").output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                let mut list = Vec::new();
                let mut cur_name: Option<String> = None;
                for line in text.lines() {
                    if !line.starts_with(' ') && !line.trim().is_empty() {
                        cur_name = line.split_whitespace().next().map(|s| s.to_string());
                    } else if let Some(name) = &cur_name {
                        let trimmed = line.trim();
                        if trimmed.contains("current") {
                            if let Some(wh) = trimmed.split_whitespace().next() {
                                if let Some((w, h)) = wh.split_once('x') {
                                    if let (Ok(w), Ok(h)) = (w.parse::<i32>(), h.parse::<i32>()) {
                                        list.push(MonitorInfo {
                                            id: name.clone(),
                                            left: 0,
                                            top: 0,
                                            width: w,
                                            height: h,
                                            is_primary: list.is_empty(),
                                        });
                                        cur_name = None;
                                    }
                                }
                            }
                        }
                    }
                }
                if !list.is_empty() {
                    return list;
                }
            }
        }
    }

    if let Ok(out) = Command::new("xrandr").arg("--query").output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut list = Vec::new();
            for line in text.lines() {
                if line.contains(" connected") {
                    let name = line.split_whitespace().next().unwrap_or("Display").to_string();
                    let is_primary = line.contains(" primary ");
                    for token in line.split_whitespace() {
                        if let Some((wh, xy)) = token.split_once('+') {
                            if let (Some((w, h)), Some((x, y))) = (wh.split_once('x'), xy.split_once('+'))
                            {
                                if let (Ok(w), Ok(h), Ok(x), Ok(y)) = (
                                    w.parse::<i32>(),
                                    h.parse::<i32>(),
                                    x.parse::<i32>(),
                                    y.parse::<i32>(),
                                ) {
                                    list.push(MonitorInfo {
                                        id: name,
                                        left: x,
                                        top: y,
                                        width: w,
                                        height: h,
                                        is_primary,
                                    });
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            if !list.is_empty() {
                return list;
            }
        }
    }

    vec![MonitorInfo {
        id: "DISPLAY-1".to_string(),
        left: 0,
        top: 0,
        width: 1920,
        height: 1080,
        is_primary: true,
    }]
}

pub fn find_wallpaper_host() -> Option<DesktopHost> {
    Some(DesktopHost)
}

pub fn set_static_wallpaper(
    path: &Path,
    fit: FitMode,
    _target_monitor: Option<&MonitorInfo>,
) -> Result<()> {
    let abs = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path_str = abs.to_string_lossy();
    let uri = format!("file://{}", path_str);
    let de = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();

    if de.contains("gnome") || de.contains("ubuntu") || de.contains("budgie") {
        let opt = match fit {
            FitMode::Fill => "zoom",
            FitMode::Fit => "scaled",
            FitMode::Stretch => "stretched",
        };
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.background", "picture-uri", &uri])
            .status();
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.background", "picture-uri-dark", &uri])
            .status();
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.background", "picture-options", opt])
            .status();
        return Ok(());
    }

    if (de.contains("kde") || de.contains("plasma")) && cmd_exists("plasma-apply-wallpaperimage") {
        let st = Command::new("plasma-apply-wallpaperimage")
            .arg(&*path_str)
            .status()?;
        if st.success() {
            return Ok(());
        }
    }

    if cmd_exists("swww") {
        let resize = match fit {
            FitMode::Fill => "crop",
            FitMode::Fit => "fit",
            FitMode::Stretch => "no",
        };
        if Command::new("swww")
            .args(["img", &path_str, "--resize", resize])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Ok(());
        }
    }

    if std::env::var_os("WAYLAND_DISPLAY").is_some() && cmd_exists("swaybg") {
        let mode = match fit {
            FitMode::Fill => "fill",
            FitMode::Fit => "fit",
            FitMode::Stretch => "stretch",
        };
        let _ = Command::new("pkill").arg("-x").arg("swaybg").status();
        if Command::new("swaybg")
            .args(["-i", &path_str, "-m", mode])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
    }

    if cmd_exists("feh") {
        let flag = match fit {
            FitMode::Fill => "--bg-fill",
            FitMode::Fit => "--bg-max",
            FitMode::Stretch => "--bg-scale",
        };
        let st = Command::new("feh").args([flag, &path_str]).status()?;
        if st.success() {
            return Ok(());
        }
    }

    anyhow::bail!("No supported wallpaper setter found (tried gsettings, plasma, swww, feh)")
}

pub struct VideoWallpaperPlayer {
    child: Child,
    ipc_sock: PathBuf,
    paused: bool,
}

impl VideoWallpaperPlayer {
    pub fn new(
        _host: DesktopHost,
        monitor: &MonitorInfo,
        video_path: &Path,
        fit_mode: FitMode,
        muted: bool,
        volume: f32,
    ) -> Result<Self> {
        let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let ipc_sock = std::env::temp_dir().join(format!(
            "aurapaper-mpv-{}-{}.sock",
            std::process::id(),
            monitor.id.replace('/', "_")
        ));
        let _ = fs::remove_file(&ipc_sock);

        let panscan = match fit_mode {
            FitMode::Fill => "1.0",
            FitMode::Fit | FitMode::Stretch => "0.0",
        };
        let vol = (volume.clamp(0.0, 1.0) * 100.0).round() as i32;
        let mute_str = if muted { "yes" } else { "no" };

        if is_wayland && cmd_exists("mpvpaper") {
            let opts = format!(
                "--loop-file=inf --no-config --hwdec=auto --panscan={panscan} --mute={mute_str} --volume={vol} --input-ipc-server={}",
                ipc_sock.display()
            );
            let child = Command::new("mpvpaper")
                .args(["-o", &opts, &monitor.id])
                .arg(video_path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .context("Failed to launch mpvpaper")?;
            return Ok(Self {
                child,
                ipc_sock,
                paused: false,
            });
        }

        if cmd_exists("mpv") {
            let child = Command::new("mpv")
                .args([
                    "--no-config",
                    "--loop-file=inf",
                    "--hwdec=auto",
                    "--wid=0",
                    &format!("--panscan={panscan}"),
                    &format!("--mute={mute_str}"),
                    &format!("--volume={vol}"),
                    &format!("--input-ipc-server={}", ipc_sock.display()),
                ])
                .arg(video_path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .context("Failed to launch mpv")?;
            return Ok(Self {
                child,
                ipc_sock,
                paused: false,
            });
        }

        anyhow::bail!("Install 'mpvpaper' (Wayland) or 'mpv' (X11) for live video wallpapers")
    }

    fn send_ipc(&self, cmd: &str) {
        if let Ok(mut stream) = UnixStream::connect(&self.ipc_sock) {
            let _ = stream.write_all(cmd.as_bytes());
            let _ = stream.write_all(b"\n");
        }
    }

    pub fn set_fit_mode(&mut self, fit_mode: FitMode) {
        let p = match fit_mode {
            FitMode::Fill => 1.0,
            FitMode::Fit | FitMode::Stretch => 0.0,
        };
        self.send_ipc(&format!("{{\"command\":[\"set_property\",\"panscan\",{p}]}}"));
    }

    pub fn set_audio(&self, muted: bool, volume: f32) {
        let vol = (volume.clamp(0.0, 1.0) * 100.0).round() as i32;
        self.send_ipc(&format!("{{\"command\":[\"set_property\",\"mute\",{muted}]}}"));
        self.send_ipc(&format!("{{\"command\":[\"set_property\",\"volume\",{vol}]}}"));
    }

    pub fn set_paused(&mut self, paused: bool) {
        if self.paused == paused {
            return;
        }
        self.paused = paused;
        self.send_ipc(&format!("{{\"command\":[\"set_property\",\"pause\",{paused}]}}"));
    }

    pub fn error_code(&self) -> Option<u32> {
        None
    }

    pub fn tick_frame(&mut self) {}
}

impl Drop for VideoWallpaperPlayer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_file(&self.ipc_sock);
    }
}

pub fn is_on_battery() -> bool {
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Ok(typ) = fs::read_to_string(path.join("type")) {
            if typ.trim() == "Mains" {
                if let Ok(online) = fs::read_to_string(path.join("online")) {
                    if online.trim() == "0" {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub fn is_fullscreen_app_active() -> bool {
    false
}

fn autostart_file() -> PathBuf {
    let cfg = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
    cfg.join("autostart").join("aurapaper.desktop")
}

pub fn is_startup_enabled() -> bool {
    autostart_file().exists()
}

pub fn set_startup_enabled(enabled: bool) -> Result<()> {
    let file = autostart_file();
    if enabled {
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let exe = std::env::current_exe()?;
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=Aura Paper\nExec=\"{}\" --minimized\nX-GNOME-Autostart-enabled=true\n",
            exe.display()
        );
        fs::write(file, content)?;
    } else if file.exists() {
        let _ = fs::remove_file(file);
    }
    Ok(())
}

pub fn generate_thumbnail(source_path: &Path, kind: WallpaperKind) -> Option<PathBuf> {
    let out_path = thumb_cache_path(source_path)?;
    if out_path.exists() {
        return Some(out_path);
    }
    match kind {
        WallpaperKind::Static => {
            let img = image::open(source_path).ok()?;
            let resized = img.resize_to_fill(320, 180, FilterType::Triangle);
            let rgb = resized.to_rgb8();
            let mut file = fs::File::create(&out_path).ok()?;
            let mut enc = JpegEncoder::new_with_quality(&mut file, 82);
            enc.encode_image(&rgb).ok()?;
            Some(out_path)
        }
        WallpaperKind::Video => {
            if cmd_exists("ffmpegthumbnailer")
                && Command::new("ffmpegthumbnailer")
                    .args(["-i"])
                    .arg(source_path)
                    .args(["-o"])
                    .arg(&out_path)
                    .args(["-s", "320"])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            {
                return Some(out_path);
            }
            if cmd_exists("ffmpeg")
                && Command::new("ffmpeg")
                    .args(["-y", "-ss", "1", "-i"])
                    .arg(source_path)
                    .args([
                        "-vframes",
                        "1",
                        "-vf",
                        "scale=320:180:force_original_aspect_ratio=increase,crop=320:180",
                    ])
                    .arg(&out_path)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            {
                return Some(out_path);
            }
            None
        }
    }
}

pub struct TrayHost;

impl TrayHost {
    pub fn new(
        _callback: impl Fn(PlatformEvent) + 'static,
        _state_fn: impl Fn() -> TrayStateSnapshot + 'static,
    ) -> Result<Self> {
        Ok(Self)
    }

    pub fn set_frame_timer(&self, _active: bool, _interval_ms: u32) {}
    pub fn set_watcher_timer(&self, _active: bool) {}
    pub fn update_tooltip(&self, _tip: &str) {}
}

pub fn generate_icon_rgba(size: i32) -> Vec<u8> {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    for y in 0..size {
        for x in 0..size {
            let fx = (x as f32 + 0.5) / s;
            let fy = (y as f32 + 0.5) / s;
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
            let alpha = ((aa - dist) / (2.0 * aa)).clamp(0.0, 1.0);
            let grad = ((fx * 0.4 + fy * 0.85) - 0.2).clamp(0.0, 1.0);
            let idx = ((y * size + x) * 4) as usize;
            rgba[idx] = (2.0 + grad * 13.0) as u8;
            rgba[idx + 1] = (4.0 + grad * 57.0) as u8;
            rgba[idx + 2] = (3.0 + grad * 43.0) as u8;
            rgba[idx + 3] = (alpha * 255.0) as u8;
        }
    }
    rgba
}
