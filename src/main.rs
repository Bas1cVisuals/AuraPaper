#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod platform;
mod ui;

use crate::config::{AppConfig, ThemeMode, WallpaperKind};
use crate::platform::{
    enumerate_monitors, find_wallpaper_host, generate_thumbnail, init_platform, init_worker_thread,
    is_fullscreen_app_active, is_on_battery, is_startup_enabled, set_startup_enabled,
    set_static_wallpaper, shutdown_worker_thread, trim_memory, DesktopHost, MonitorInfo,
    PauseReason, PlatformEvent, TrayHost, TrayStateSnapshot, VideoWallpaperPlayer,
};
use crate::ui::{AppEvent, SettingsPatch, UiStatePayload, UiWindow};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};

struct EngineState {
    config: AppConfig,
    monitors: Vec<MonitorInfo>,
    host: Option<DesktopHost>,
    players: HashMap<String, VideoWallpaperPlayer>,
    manual_paused: bool,
    fullscreen_paused: bool,
    battery_paused: bool,
    session_locked: bool,
    last_error: Option<String>,
}

fn log_line(msg: &str) {
    let dir = AppConfig::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("aurapaper.log");
    // Cap log file at ~128 KB to avoid unbounded growth
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > 128 * 1024 {
            let _ = std::fs::remove_file(&path);
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        use std::io::Write;
        let _ = writeln!(f, "{}", msg);
    }
}

impl EngineState {
    fn new() -> Self {
        let mut config = AppConfig::load();
        config.settings.launch_on_startup = is_startup_enabled();
        let monitors = enumerate_monitors();
        let host = find_wallpaper_host();
        Self {
            config,
            monitors,
            host,
            players: HashMap::new(),
            manual_paused: false,
            fullscreen_paused: false,
            battery_paused: false,
            session_locked: false,
            last_error: None,
        }
    }

    fn effective_pause_reason(&self) -> PauseReason {
        if self.session_locked {
            PauseReason::SessionLocked
        } else if self.manual_paused {
            PauseReason::Manual
        } else if self.config.settings.pause_on_fullscreen && self.fullscreen_paused {
            PauseReason::Fullscreen
        } else if self.config.settings.pause_on_battery && self.battery_paused {
            PauseReason::Battery
        } else {
            PauseReason::None
        }
    }

    fn has_live(&self) -> bool {
        !self.players.is_empty()
    }

    fn apply_all_configured(&mut self, tray: &TrayHost) {
        self.monitors = enumerate_monitors();
        self.host = find_wallpaper_host();
        self.players.clear();
        self.last_error = None;

        let monitors = self.monitors.clone();
        for mon in &monitors {
            if let Some(item) = self.config.wallpaper_for_monitor(&mon.id).cloned() {
                if !item.path.exists() {
                    let msg = format!("File not found: {}", item.path.display());
                    log_line(&msg);
                    self.last_error = Some(msg);
                    continue;
                }
                match item.kind {
                    WallpaperKind::Static => {
                        let target = if self.config.settings.apply_to_all {
                            None
                        } else {
                            Some(mon)
                        };
                        if let Err(e) =
                            set_static_wallpaper(&item.path, self.config.settings.fit_mode, target)
                        {
                            let msg = format!("Static wallpaper error: {e:#}");
                            log_line(&msg);
                            self.last_error = Some(msg);
                        }
                        if self.config.settings.apply_to_all {
                            break;
                        }
                    }
                    WallpaperKind::Video => {
                        if let Some(host) = self.host {
                            match VideoWallpaperPlayer::new(
                                host,
                                mon,
                                &item.path,
                                self.config.settings.fit_mode,
                                self.config.settings.muted,
                                self.config.settings.volume,
                            ) {
                                Ok(mut player) => {
                                    let paused = self.effective_pause_reason() != PauseReason::None;
                                    player.set_paused(paused);
                                    self.players.insert(mon.id.clone(), player);
                                }
                                Err(e) => {
                                    let msg = format!("Video player init failed: {e:#}");
                                    log_line(&msg);
                                    self.last_error = Some(msg);
                                }
                            }
                        } else {
                            let msg = "Desktop host unavailable".to_string();
                            log_line(&msg);
                            self.last_error = Some(msg);
                        }
                    }
                }
            }
        }

        self.sync_playback_timer(tray);
    }

    fn sync_playback_timer(&mut self, tray: &TrayHost) {
        let reason = self.effective_pause_reason();
        let paused = reason != PauseReason::None;
        for player in self.players.values_mut() {
            player.set_paused(paused);
        }
        let has_live = !self.players.is_empty();
        let active = !paused && has_live;
        let interval = if self.config.settings.eco_mode { 33 } else { 16 };
        tray.set_frame_timer(active, interval);
        tray.set_watcher_timer(has_live);

        let tip = if !has_live {
            "Aura Paper — Static / Idle"
        } else if paused {
            "Aura Paper — Live Paused"
        } else {
            "Aura Paper — Live Playing"
        };
        tray.update_tooltip(tip);
    }

    fn apply_settings_patch(&mut self, patch: SettingsPatch, tray: &TrayHost) {
        let mut reapply_static_fit = false;
        let mut reapply_monitors = false;

        if let Some(fit) = patch.fit_mode {
            self.config.settings.fit_mode = fit;
            for p in self.players.values_mut() {
                p.set_fit_mode(fit);
            }
            reapply_static_fit = true;
        }
        if let Some(theme) = patch.theme {
            self.config.settings.theme = theme;
        }
        if let Some(muted) = patch.muted {
            self.config.settings.muted = muted;
        }
        if let Some(vol) = patch.volume {
            self.config.settings.volume = vol.clamp(0.0, 1.0);
        }
        for p in self.players.values() {
            p.set_audio(self.config.settings.muted, self.config.settings.volume);
        }

        if let Some(pf) = patch.pause_on_fullscreen {
            self.config.settings.pause_on_fullscreen = pf;
        }
        if let Some(pb) = patch.pause_on_battery {
            self.config.settings.pause_on_battery = pb;
        }
        if let Some(eco) = patch.eco_mode {
            self.config.settings.eco_mode = eco;
        }
        if let Some(sm) = patch.start_minimized {
            self.config.settings.start_minimized = sm;
        }
        if let Some(all) = patch.apply_to_all {
            if self.config.settings.apply_to_all != all {
                self.config.settings.apply_to_all = all;
                reapply_monitors = true;
            }
        }
        if let Some(startup_flag) = patch.launch_on_startup {
            if set_startup_enabled(startup_flag).is_ok() {
                self.config.settings.launch_on_startup = startup_flag;
            }
        }

        let _ = self.config.save();

        if reapply_monitors || (reapply_static_fit && self.players.is_empty()) {
            self.apply_all_configured(tray);
        } else {
            self.sync_playback_timer(tray);
        }
    }

    fn ui_payload(&self) -> UiStatePayload {
        UiStatePayload::build(
            &self.config,
            &self.monitors,
            self.effective_pause_reason(),
            self.has_live(),
            self.last_error.clone(),
        )
    }
}

fn spawn_thumb_worker(
    items: Vec<(String, PathBuf, WallpaperKind)>,
    proxy: EventLoopProxy<AppEvent>,
) {
    if items.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        init_worker_thread();
        for (id, path, kind) in items {
            if let Some(thumb) = generate_thumbnail(&path, kind) {
                let _ = proxy.send_event(AppEvent::ThumbReady(id, thumb));
            }
        }
        shutdown_worker_thread();
    });
}

fn main() {
    let _platform_runtime = match init_platform() {
        Some(rt) => rt,
        None => return,
    };

    let start_minimized_arg = std::env::args().any(|a| a == "--minimized");

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let state = Rc::new(RefCell::new(EngineState::new()));

    let tray_proxy = proxy.clone();
    let tray_state = state.clone();
    let tray = TrayHost::new(
        move |action| {
            let ev = match action {
                PlatformEvent::OpenUi => AppEvent::OpenUi,
                PlatformEvent::TogglePause => AppEvent::TogglePause,
                PlatformEvent::ToggleMute => AppEvent::ToggleMute,
                PlatformEvent::ToggleStartup => AppEvent::ToggleStartup,
                PlatformEvent::Quit => AppEvent::Quit,
                PlatformEvent::FrameTick => AppEvent::FrameTick,
                PlatformEvent::WatcherTick => AppEvent::WatcherTick,
                PlatformEvent::SessionLocked(locked) => AppEvent::SessionLocked(locked),
                PlatformEvent::TaskbarCreated => AppEvent::TaskbarCreated,
                PlatformEvent::DisplayChanged => AppEvent::DisplayChanged,
            };
            let _ = tray_proxy.send_event(ev);
        },
        move || {
            if let Ok(st) = tray_state.try_borrow() {
                TrayStateSnapshot {
                    paused: st.effective_pause_reason() != PauseReason::None,
                    muted: st.config.settings.muted,
                    startup: st.config.settings.launch_on_startup,
                    has_live: st.has_live(),
                }
            } else {
                TrayStateSnapshot {
                    paused: false,
                    muted: true,
                    startup: false,
                    has_live: false,
                }
            }
        },
    )
    .expect("Failed to initialize system tray");

    let mut initial_open = !start_minimized_arg;
    let mut missing_thumbs = Vec::new();
    {
        let mut st = state.borrow_mut();
        if (start_minimized_arg || st.config.settings.start_minimized)
            && (st.config.active_wallpaper_id.is_some() || !st.config.per_monitor.is_empty())
        {
            initial_open = false;
        }
        st.apply_all_configured(&tray);
        for w in &st.config.wallpapers {
            if w.thumb_path.as_ref().map(|p| !p.exists()).unwrap_or(true) && w.path.exists() {
                missing_thumbs.push((w.id.clone(), w.path.clone(), w.kind));
            }
        }
    }
    spawn_thumb_worker(missing_thumbs, proxy.clone());

    let mut ui_window: Option<UiWindow> = None;
    if initial_open {
        let _ = proxy.send_event(AppEvent::OpenUi);
    }

    event_loop.run(move |event, target, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                #[cfg(target_os = "windows")]
                {
                    ui_window = None;
                    trim_memory();
                }
                #[cfg(not(target_os = "windows"))]
                {
                    // On Linux without a tray backend, closing the window exits cleanly.
                    ui_window = None;
                    state.borrow_mut().players.clear();
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(ev) => match ev {
                AppEvent::OpenUi => {
                    if let Some(ui) = &ui_window {
                        ui.focus();
                    } else {
                        let st = state.borrow();
                        let dark = st.config.settings.theme == ThemeMode::Dark;
                        if let Ok(ui) = UiWindow::create(target, proxy.clone(), dark) {
                            ui.push_state(&st.ui_payload());
                            ui_window = Some(ui);
                        }
                    }
                }
                AppEvent::UiReady => {
                    if let Some(ui) = &ui_window {
                        let st = state.borrow();
                        ui.push_state(&st.ui_payload());
                    }
                }
                AppEvent::ThumbReady(id, thumb) => {
                    let mut st = state.borrow_mut();
                    if let Some(w) = st.config.wallpapers.iter_mut().find(|w| w.id == id) {
                        w.thumb_path = Some(thumb);
                        let _ = st.config.save();
                        if let Some(ui) = &ui_window {
                            ui.push_state(&st.ui_payload());
                        }
                    }
                }
                AppEvent::DragOverlay(active) => {
                    if let Some(ui) = &ui_window {
                        ui.set_drag_overlay(active);
                    }
                }
                AppEvent::FrameTick => {
                    let mut new_err: Option<String> = None;
                    if let Ok(mut st) = state.try_borrow_mut() {
                        let had_err = st.last_error.is_some();
                        for player in st.players.values_mut() {
                            player.tick_frame();
                            if !had_err && new_err.is_none() {
                                if let Some(code) = player.error_code() {
                                    new_err = Some(format!(
                                        "MediaEngine playback error (code 0x{:08X})",
                                        code
                                    ));
                                }
                            }
                        }
                        if let Some(err) = new_err {
                            log_line(&err);
                            st.last_error = Some(err);
                            if let Some(ui) = &ui_window {
                                ui.push_state(&st.ui_payload());
                            }
                        }
                    }
                }
                AppEvent::WatcherTick => {
                    let mut changed = false;
                    if let Ok(mut st) = state.try_borrow_mut() {
                        if st.has_live() {
                            let fs = is_fullscreen_app_active();
                            let bat = is_on_battery();
                            if st.fullscreen_paused != fs || st.battery_paused != bat {
                                st.fullscreen_paused = fs;
                                st.battery_paused = bat;
                                st.sync_playback_timer(&tray);
                                changed = true;
                            }
                        }
                        if changed {
                            if let Some(ui) = &ui_window {
                                ui.push_state(&st.ui_payload());
                            }
                        }
                    }
                }
                AppEvent::SessionLocked(locked) => {
                    let mut st = state.borrow_mut();
                    st.session_locked = locked;
                    st.sync_playback_timer(&tray);
                }
                AppEvent::TaskbarCreated | AppEvent::DisplayChanged => {
                    let mut st = state.borrow_mut();
                    st.apply_all_configured(&tray);
                    if let Some(ui) = &ui_window {
                        ui.push_state(&st.ui_payload());
                    }
                }
                AppEvent::TogglePause => {
                    let mut st = state.borrow_mut();
                    st.manual_paused = !st.manual_paused;
                    st.sync_playback_timer(&tray);
                    if let Some(ui) = &ui_window {
                        ui.push_state(&st.ui_payload());
                    }
                }
                AppEvent::ToggleMute => {
                    let mut st = state.borrow_mut();
                    let next = !st.config.settings.muted;
                    st.apply_settings_patch(
                        SettingsPatch {
                            fit_mode: None,
                            theme: None,
                            muted: Some(next),
                            volume: None,
                            pause_on_fullscreen: None,
                            pause_on_battery: None,
                            eco_mode: None,
                            launch_on_startup: None,
                            start_minimized: None,
                            apply_to_all: None,
                        },
                        &tray,
                    );
                    if let Some(ui) = &ui_window {
                        ui.push_state(&st.ui_payload());
                    }
                }
                AppEvent::ToggleStartup => {
                    let mut st = state.borrow_mut();
                    let next = !st.config.settings.launch_on_startup;
                    st.apply_settings_patch(
                        SettingsPatch {
                            fit_mode: None,
                            theme: None,
                            muted: None,
                            volume: None,
                            pause_on_fullscreen: None,
                            pause_on_battery: None,
                            eco_mode: None,
                            launch_on_startup: Some(next),
                            start_minimized: None,
                            apply_to_all: None,
                        },
                        &tray,
                    );
                    if let Some(ui) = &ui_window {
                        ui.push_state(&st.ui_payload());
                    }
                }
                AppEvent::PickFiles => {
                    let files = rfd::FileDialog::new()
                        .set_title("Choose Wallpapers or Live Videos")
                        .add_filter(
                            "Wallpapers & Videos",
                            &[
                                "mp4", "webm", "mkv", "mov", "wmv", "avi", "m4v", "png", "jpg",
                                "jpeg", "webp", "bmp",
                            ],
                        )
                        .pick_files();
                    if let Some(paths) = files {
                        let _ = proxy.send_event(AppEvent::AddFiles(paths));
                    }
                }
                AppEvent::AddFiles(paths) => {
                    let mut to_thumb = Vec::new();
                    let mut first_added_id: Option<String> = None;
                    {
                        let mut st = state.borrow_mut();
                        for path in paths {
                            if let Some(item) = st.config.add_wallpaper(path, None) {
                                if first_added_id.is_none() {
                                    first_added_id = Some(item.id.clone());
                                }
                                to_thumb.push((item.id, item.path, item.kind));
                            }
                        }
                        if st.config.active_wallpaper_id.is_none() {
                            if let Some(id) = first_added_id {
                                st.config.active_wallpaper_id = Some(id);
                                st.apply_all_configured(&tray);
                            }
                        }
                        let _ = st.config.save();
                        if let Some(ui) = &ui_window {
                            ui.push_state(&st.ui_payload());
                        }
                    }
                    spawn_thumb_worker(to_thumb, proxy.clone());
                }
                AppEvent::ApplyWallpaper { id, monitor_id } => {
                    let mut st = state.borrow_mut();
                    st.manual_paused = false;
                    if st.config.settings.apply_to_all || monitor_id.is_none() {
                        st.config.active_wallpaper_id = Some(id);
                    } else if let Some(mid) = monitor_id {
                        st.config.per_monitor.insert(mid, id);
                    }
                    let _ = st.config.save();
                    st.apply_all_configured(&tray);
                    if let Some(ui) = &ui_window {
                        ui.push_state(&st.ui_payload());
                    }
                }
                AppEvent::RemoveWallpaper(id) => {
                    let mut st = state.borrow_mut();
                    let was_active = st.config.active_wallpaper_id.as_deref() == Some(&id)
                        || st.config.per_monitor.values().any(|v| v == &id);
                    st.config.remove_wallpaper(&id);
                    let _ = st.config.save();
                    if was_active {
                        st.apply_all_configured(&tray);
                    }
                    if let Some(ui) = &ui_window {
                        ui.push_state(&st.ui_payload());
                    }
                }
                AppEvent::StopLive => {
                    let mut st = state.borrow_mut();
                    st.players.clear();
                    st.config.active_wallpaper_id = None;
                    st.config.per_monitor.clear();
                    let _ = st.config.save();
                    st.sync_playback_timer(&tray);
                    if let Some(ui) = &ui_window {
                        ui.push_state(&st.ui_payload());
                    }
                }
                AppEvent::UpdateSettings(patch) => {
                    let mut st = state.borrow_mut();
                    st.apply_settings_patch(patch, &tray);
                    if let Some(ui) = &ui_window {
                        ui.set_theme(st.config.settings.theme == ThemeMode::Dark);
                        ui.push_state(&st.ui_payload());
                    }
                }
                AppEvent::Quit => {
                    ui_window = None;
                    state.borrow_mut().players.clear();
                    *control_flow = ControlFlow::Exit;
                }
            },
            Event::LoopDestroyed => {
                state.borrow_mut().players.clear();
            }
            _ => {}
        }
    });
}
