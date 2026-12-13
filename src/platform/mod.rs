use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
pub struct MonitorInfo {
    pub id: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseReason {
    None,
    Manual,
    Fullscreen,
    Battery,
    SessionLocked,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
pub enum PlatformEvent {
    OpenUi,
    TogglePause,
    ToggleMute,
    ToggleStartup,
    Quit,
    FrameTick,
    WatcherTick,
    SessionLocked(bool),
    TaskbarCreated,
    DisplayChanged,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub struct TrayStateSnapshot {
    pub paused: bool,
    pub muted: bool,
    pub startup: bool,
    pub has_live: bool,
}

#[cfg(target_os = "windows")]
mod windows_backend;
#[cfg(target_os = "windows")]
pub use windows_backend::*;

#[cfg(target_os = "linux")]
mod linux_backend;
#[cfg(target_os = "linux")]
pub use linux_backend::*;

#[cfg(target_os = "macos")]
mod macos_backend;
#[cfg(target_os = "macos")]
pub use macos_backend::*;

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
mod fallback_backend;
#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
pub use fallback_backend::*;

pub fn thumb_cache_path(source_path: &std::path::Path) -> Option<PathBuf> {
    let thumbs_dir = crate::config::AppConfig::thumbs_dir();
    if std::fs::create_dir_all(&thumbs_dir).is_err() {
        return None;
    }
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in source_path.to_string_lossy().as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    Some(thumbs_dir.join(format!("thumb_{:016x}.jpg", hash)))
}
