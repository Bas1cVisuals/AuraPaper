use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperKind {
    Static,
    Video,
}

impl WallpaperKind {
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "bmp" => Some(Self::Static),
            "mp4" | "webm" | "mkv" | "mov" | "wmv" | "avi" | "m4v" => Some(Self::Video),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FitMode {
    #[default]
    Fill,
    Fit,
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WallpaperItem {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub kind: WallpaperKind,
    pub thumb_path: Option<PathBuf>,
    pub added_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub fit_mode: FitMode,
    pub theme: ThemeMode,
    pub muted: bool,
    pub volume: f32,
    pub pause_on_fullscreen: bool,
    pub pause_on_battery: bool,
    pub eco_mode: bool,
    pub launch_on_startup: bool,
    pub start_minimized: bool,
    pub apply_to_all: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            fit_mode: FitMode::Fill,
            theme: ThemeMode::Dark,
            muted: true,
            volume: 0.4,
            pause_on_fullscreen: true,
            pause_on_battery: true,
            eco_mode: false,
            launch_on_startup: false,
            start_minimized: true,
            apply_to_all: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppConfig {
    pub wallpapers: Vec<WallpaperItem>,
    pub active_wallpaper_id: Option<String>,
    pub per_monitor: HashMap<String, String>,
    pub settings: Settings,
}

pub fn normalize_windows_path(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{}", stripped))
    } else if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path
    }
}

impl AppConfig {
    pub fn data_dir() -> PathBuf {
        #[cfg(target_os = "windows")]
        {
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                return PathBuf::from(local).join("Aurapaper");
            }
            if let Some(home) = std::env::var_os("USERPROFILE") {
                return PathBuf::from(home).join(".aurapaper");
            }
            PathBuf::from(".aurapaper")
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
                return PathBuf::from(xdg).join("aurapaper");
            }
            if let Some(home) = std::env::var_os("HOME") {
                return PathBuf::from(home).join(".local/share/aurapaper");
            }
            PathBuf::from(".aurapaper")
        }
    }

    pub fn thumbs_dir() -> PathBuf {
        Self::data_dir().join("thumbs")
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut cfg) = serde_json::from_str::<Self>(&raw) {
                cfg.settings.volume = cfg.settings.volume.clamp(0.0, 1.0);
                for w in &mut cfg.wallpapers {
                    w.path = normalize_windows_path(w.path.clone());
                }
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<()> {
        let dir = Self::data_dir();
        fs::create_dir_all(&dir).with_context(|| format!("create dir {}", dir.display()))?;
        let thumbs = Self::thumbs_dir();
        fs::create_dir_all(&thumbs).with_context(|| format!("create dir {}", thumbs.display()))?;

        let path = Self::config_path();
        let tmp = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn add_wallpaper(&mut self, path: PathBuf, thumb_path: Option<PathBuf>) -> Option<WallpaperItem> {
        let kind = WallpaperKind::from_path(&path)?;
        let canonical = normalize_windows_path(fs::canonicalize(&path).unwrap_or(path));

        if let Some(existing) = self.wallpapers.iter_mut().find(|w| w.path == canonical) {
            if existing.thumb_path.is_none() && thumb_path.is_some() {
                existing.thumb_path = thumb_path;
            }
            return Some(existing.clone());
        }

        let name = canonical
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Wallpaper")
            .to_string();

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let id = make_id(&canonical, now);
        let item = WallpaperItem {
            id,
            name,
            path: canonical,
            kind,
            thumb_path,
            added_at: now,
        };
        self.wallpapers.insert(0, item.clone());
        Some(item)
    }

    pub fn remove_wallpaper(&mut self, id: &str) -> bool {
        let before = self.wallpapers.len();
        if let Some(item) = self.wallpapers.iter().find(|w| w.id == id) {
            if let Some(thumb) = &item.thumb_path {
                let _ = fs::remove_file(thumb);
            }
        }
        self.wallpapers.retain(|w| w.id != id);
        if self.active_wallpaper_id.as_deref() == Some(id) {
            self.active_wallpaper_id = None;
        }
        self.per_monitor.retain(|_, v| v != id);
        self.wallpapers.len() != before
    }

    pub fn find_wallpaper(&self, id: &str) -> Option<&WallpaperItem> {
        self.wallpapers.iter().find(|w| w.id == id)
    }

    pub fn wallpaper_for_monitor(&self, monitor_id: &str) -> Option<&WallpaperItem> {
        if self.settings.apply_to_all {
            self.active_wallpaper_id
                .as_deref()
                .and_then(|id| self.find_wallpaper(id))
        } else {
            self.per_monitor
                .get(monitor_id)
                .or(self.active_wallpaper_id.as_ref())
                .and_then(|id| self.find_wallpaper(id))
        }
    }
}

fn make_id(path: &Path, ts: u64) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in path.to_string_lossy().as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("wp_{:016x}_{}", hash, ts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_supported_extensions() {
        assert_eq!(
            WallpaperKind::from_path(Path::new("forest.PNG")),
            Some(WallpaperKind::Static)
        );
        assert_eq!(
            WallpaperKind::from_path(Path::new("loop.mp4")),
            Some(WallpaperKind::Video)
        );
        assert_eq!(
            WallpaperKind::from_path(Path::new("clip.WebM")),
            Some(WallpaperKind::Video)
        );
        assert_eq!(WallpaperKind::from_path(Path::new("notes.txt")), None);
    }

    #[test]
    fn add_deduplicates_and_remove_cleans_active() {
        let mut cfg = AppConfig::default();
        let a = cfg
            .add_wallpaper(PathBuf::from("C:/nonexistent/alpha.mp4"), None)
            .unwrap();
        let b = cfg
            .add_wallpaper(PathBuf::from("C:/nonexistent/alpha.mp4"), None)
            .unwrap();
        assert_eq!(a.id, b.id);
        assert_eq!(cfg.wallpapers.len(), 1);

        cfg.active_wallpaper_id = Some(a.id.clone());
        cfg.per_monitor.insert("DISPLAY1".into(), a.id.clone());
        assert!(cfg.remove_wallpaper(&a.id));
        assert!(cfg.wallpapers.is_empty());
        assert!(cfg.active_wallpaper_id.is_none());
        assert!(cfg.per_monitor.is_empty());
    }

    #[test]
    fn per_monitor_assignment_and_fallback() {
        let mut cfg = AppConfig::default();
        let a = cfg
            .add_wallpaper(PathBuf::from("C:/nonexistent/a.png"), None)
            .unwrap();
        let b = cfg
            .add_wallpaper(PathBuf::from("C:/nonexistent/b.mp4"), None)
            .unwrap();

        cfg.active_wallpaper_id = Some(a.id.clone());
        cfg.per_monitor.insert("DISPLAY2".into(), b.id.clone());

        // apply_to_all = true uses active_wallpaper_id everywhere
        assert_eq!(cfg.wallpaper_for_monitor("DISPLAY2").unwrap().id, a.id);

        // apply_to_all = false uses per_monitor and falls back to active_wallpaper_id
        cfg.settings.apply_to_all = false;
        assert_eq!(cfg.wallpaper_for_monitor("DISPLAY2").unwrap().id, b.id);
        assert_eq!(cfg.wallpaper_for_monitor("DISPLAY1").unwrap().id, a.id);
    }
}
