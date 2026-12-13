use crate::config::{AppConfig, FitMode, Settings, ThemeMode, WallpaperKind};
use crate::platform::{generate_icon_rgba, set_window_titlebar_theme, MonitorInfo, PauseReason};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fs;
use std::path::PathBuf;
use tao::dpi::LogicalSize;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
#[cfg(target_os = "windows")]
use tao::platform::windows::WindowExtWindows;
use tao::window::{Icon, Window, WindowBuilder};
use wry::http::{header::CONTENT_TYPE, Response, StatusCode};
use wry::{DragDropEvent, WebContext, WebView, WebViewBuilder};

#[derive(Debug, Clone)]
pub enum AppEvent {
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
    UiReady,
    DragOverlay(bool),
    PickFiles,
    AddFiles(Vec<PathBuf>),
    ThumbReady(String, PathBuf),
    ApplyWallpaper {
        id: String,
        monitor_id: Option<String>,
    },
    RemoveWallpaper(String),
    StopLive,
    UpdateSettings(SettingsPatch),
}

#[derive(Debug, Clone, Deserialize)]
pub struct SettingsPatch {
    pub fit_mode: Option<FitMode>,
    pub theme: Option<ThemeMode>,
    pub muted: Option<bool>,
    pub volume: Option<f32>,
    pub pause_on_fullscreen: Option<bool>,
    pub pause_on_battery: Option<bool>,
    pub eco_mode: Option<bool>,
    pub launch_on_startup: Option<bool>,
    pub start_minimized: Option<bool>,
    pub apply_to_all: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum UiCommand {
    Ready,
    PickFiles,
    Apply {
        id: String,
        monitor_id: Option<String>,
    },
    Remove {
        id: String,
    },
    TogglePause,
    StopLive,
    UpdateSettings {
        #[serde(flatten)]
        patch: SettingsPatch,
    },
}

#[derive(Serialize)]
struct UiWallpaperItem {
    id: String,
    name: String,
    kind: WallpaperKind,
    thumb_name: Option<String>,
}

#[derive(Serialize)]
pub struct UiStatePayload {
    wallpapers: Vec<UiWallpaperItem>,
    active_wallpaper_id: Option<String>,
    per_monitor: std::collections::HashMap<String, String>,
    monitors: Vec<MonitorInfo>,
    settings: Settings,
    pause_reason: PauseReason,
    has_live: bool,
    last_error: Option<String>,
}

impl UiStatePayload {
    pub fn build(
        config: &AppConfig,
        monitors: &[MonitorInfo],
        pause_reason: PauseReason,
        has_live: bool,
        last_error: Option<String>,
    ) -> Self {
        let wallpapers = config
            .wallpapers
            .iter()
            .map(|w| UiWallpaperItem {
                id: w.id.clone(),
                name: w.name.clone(),
                kind: w.kind,
                thumb_name: w
                    .thumb_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_string()),
            })
            .collect();

        Self {
            wallpapers,
            active_wallpaper_id: config.active_wallpaper_id.clone(),
            per_monitor: config.per_monitor.clone(),
            monitors: monitors.to_vec(),
            settings: config.settings.clone(),
            pause_reason,
            has_live,
            last_error,
        }
    }
}

pub struct UiWindow {
    pub window: Window,
    webview: WebView,
    _web_context: WebContext,
}

impl UiWindow {
    pub fn create(
        target: &EventLoopWindowTarget<AppEvent>,
        proxy: EventLoopProxy<AppEvent>,
        dark_theme: bool,
    ) -> Result<Self> {
        let icon = Icon::from_rgba(generate_icon_rgba(32), 32, 32).ok();
        let window = WindowBuilder::new()
            .with_title("Aura Paper")
            .with_window_icon(icon)
            .with_inner_size(LogicalSize::new(980.0, 660.0))
            .with_min_inner_size(LogicalSize::new(740.0, 480.0))
            .build(target)?;

        apply_titlebar_theme(&window, dark_theme);

        let mut web_context = WebContext::new(Some(AppConfig::data_dir().join("webview")));

        let ipc_proxy = proxy.clone();
        let dnd_proxy = proxy.clone();
        let drag_proxy = proxy.clone();

        let bg = if dark_theme {
            (0, 0, 0, 255)
        } else {
            (249, 244, 237, 255)
        };

        let webview = WebViewBuilder::with_web_context(&mut web_context)
            .with_background_color(bg)
            .with_custom_protocol("aurapaper".to_string(), |_id, req| {
                serve_asset(req.uri().path())
            })
            .with_ipc_handler(move |req| {
                if let Ok(cmd) = serde_json::from_str::<UiCommand>(req.body()) {
                    match cmd {
                        UiCommand::Ready => {
                            let _ = ipc_proxy.send_event(AppEvent::UiReady);
                        }
                        UiCommand::PickFiles => {
                            let _ = ipc_proxy.send_event(AppEvent::PickFiles);
                        }
                        UiCommand::Apply { id, monitor_id } => {
                            let _ = ipc_proxy.send_event(AppEvent::ApplyWallpaper { id, monitor_id });
                        }
                        UiCommand::Remove { id } => {
                            let _ = ipc_proxy.send_event(AppEvent::RemoveWallpaper(id));
                        }
                        UiCommand::TogglePause => {
                            let _ = ipc_proxy.send_event(AppEvent::TogglePause);
                        }
                        UiCommand::StopLive => {
                            let _ = ipc_proxy.send_event(AppEvent::StopLive);
                        }
                        UiCommand::UpdateSettings { patch } => {
                            let _ = ipc_proxy.send_event(AppEvent::UpdateSettings(patch));
                        }
                    }
                }
            })
            .with_drag_drop_handler(move |ev| {
                match ev {
                    DragDropEvent::Enter { .. } => {
                        let _ = drag_proxy.send_event(AppEvent::DragOverlay(true));
                    }
                    DragDropEvent::Drop { paths, .. } => {
                        let _ = drag_proxy.send_event(AppEvent::DragOverlay(false));
                        let _ = dnd_proxy.send_event(AppEvent::AddFiles(paths));
                    }
                    DragDropEvent::Leave => {
                        let _ = drag_proxy.send_event(AppEvent::DragOverlay(false));
                    }
                    DragDropEvent::Over { .. } => {}
                    _ => {}
                }
                true
            })
            .with_url("http://aurapaper.localhost/index.html")
            .build(&window)?;

        Ok(Self {
            window,
            webview,
            _web_context: web_context,
        })
    }

    pub fn push_state(&self, payload: &UiStatePayload) {
        if let Ok(json) = serde_json::to_string(payload) {
            let script = format!("window.__AURAPAPER_SYNC__ && window.__AURAPAPER_SYNC__({});", json);
            let _ = self.webview.evaluate_script(&script);
        }
    }

    pub fn set_drag_overlay(&self, active: bool) {
        let script = format!(
            "window.__AURAPAPER_DRAG__ && window.__AURAPAPER_DRAG__({});",
            active
        );
        let _ = self.webview.evaluate_script(&script);
    }

    pub fn focus(&self) {
        self.window.set_minimized(false);
        self.window.set_focus();
    }

    pub fn set_theme(&self, dark: bool) {
        apply_titlebar_theme(&self.window, dark);
    }
}

fn apply_titlebar_theme(window: &Window, dark: bool) {
    #[cfg(target_os = "windows")]
    set_window_titlebar_theme(window.hwnd(), dark);
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, dark);
        set_window_titlebar_theme(0, dark);
    }
}

fn serve_asset(path: &str) -> Response<Cow<'static, [u8]>> {
    match path {
        "/" | "/index.html" => Response::builder()
            .header(CONTENT_TYPE, "text/html; charset=utf-8")
            .body(Cow::Borrowed(include_bytes!("ui/index.html") as &[u8]))
            .unwrap(),
        "/styles.css" => Response::builder()
            .header(CONTENT_TYPE, "text/css; charset=utf-8")
            .body(Cow::Borrowed(include_bytes!("ui/styles.css") as &[u8]))
            .unwrap(),
        "/app.js" => Response::builder()
            .header(CONTENT_TYPE, "application/javascript; charset=utf-8")
            .body(Cow::Borrowed(include_bytes!("ui/app.js") as &[u8]))
            .unwrap(),
        _ if path.starts_with("/thumb/") => {
            let name = path.trim_start_matches("/thumb/");
            let safe_name = std::path::Path::new(name)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            if !safe_name.is_empty() {
                let full = AppConfig::thumbs_dir().join(safe_name);
                if let Ok(bytes) = fs::read(&full) {
                    let mime = if safe_name.ends_with(".jpg") || safe_name.ends_with(".jpeg") {
                        "image/jpeg"
                    } else {
                        "image/png"
                    };
                    return Response::builder()
                        .header(CONTENT_TYPE, mime)
                        .body(Cow::Owned(bytes))
                        .unwrap();
                }
            }
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Cow::Borrowed(b"Not found" as &[u8]))
                .unwrap()
        }
        _ => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Cow::Borrowed(b"Not found" as &[u8]))
            .unwrap(),
    }
}
