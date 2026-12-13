use crate::platform::windows_backend::to_wide;
use crate::platform::{PlatformEvent, TrayStateSnapshot};
use anyhow::Result;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, GetCursorPos, GetWindowLongPtrW, KillTimer,
    PostMessageW, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow, SetTimer,
    SetWindowLongPtrW, TrackPopupMenu, GWLP_USERDATA, HICON, ICONINFO, MF_CHECKED, MF_SEPARATOR,
    MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, WM_APP, WM_COMMAND,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER,
    WM_WTSSESSION_CHANGE, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
};

pub const WM_TRAYICON: u32 = WM_APP + 10;
const TIMER_FRAME_ID: usize = 1;
const TIMER_WATCHER_ID: usize = 2;

const CMD_OPEN: usize = 1001;
const CMD_TOGGLE_PAUSE: usize = 1002;
const CMD_TOGGLE_MUTE: usize = 1003;
const CMD_TOGGLE_STARTUP: usize = 1004;
const CMD_QUIT: usize = 1005;

const WTS_SESSION_LOCK_CODE: usize = 0x7;
const WTS_SESSION_UNLOCK_CODE: usize = 0x8;

struct TrayContext {
    callback: Box<dyn Fn(PlatformEvent)>,
    state_fn: Box<dyn Fn() -> TrayStateSnapshot>,
    taskbar_created_msg: u32,
    hicon: HICON,
}

pub struct TrayHost {
    pub hwnd: HWND,
    hicon: HICON,
}

impl TrayHost {
    pub fn new(
        callback: impl Fn(PlatformEvent) + 'static,
        state_fn: impl Fn() -> TrayStateSnapshot + 'static,
    ) -> Result<Self> {
        let hicon = create_aurapaper_icon();
        let taskbar_created_msg =
            unsafe { RegisterWindowMessageW(PCWSTR(to_wide("TaskbarCreated").as_ptr())) };

        let ctx = Box::new(TrayContext {
            callback: Box::new(callback),
            state_fn: Box::new(state_fn),
            taskbar_created_msg,
            hicon,
        });
        let ctx_ptr = Box::into_raw(ctx);

        unsafe {
            let hinstance: HINSTANCE = GetModuleHandleW(None)?.into();
            let cls = to_wide("AurapaperTrayWindow");
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(tray_wnd_proc),
                hInstance: hinstance,
                lpszClassName: PCWSTR(cls.as_ptr()),
                ..Default::default()
            };
            RegisterClassExW(&wc);

            let title = to_wide("Aura Paper Tray");
            let hwnd = CreateWindowExW(
                Default::default(),
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                0,
                0,
                None,
                None,
                hinstance,
                None,
            )?;

            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ctx_ptr as isize);
            let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            add_tray_icon(hwnd, hicon, "Aura Paper");

            Ok(Self { hwnd, hicon })
        }
    }

    pub fn set_frame_timer(&self, active: bool, interval_ms: u32) {
        unsafe {
            if active {
                SetTimer(self.hwnd, TIMER_FRAME_ID, interval_ms.max(8), None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_FRAME_ID);
            }
        }
    }

    pub fn set_watcher_timer(&self, active: bool) {
        unsafe {
            if active {
                SetTimer(self.hwnd, TIMER_WATCHER_ID, 500, None);
            } else {
                let _ = KillTimer(self.hwnd, TIMER_WATCHER_ID);
            }
        }
    }

    pub fn update_tooltip(&self, tip: &str) {
        unsafe {
            let mut nid = build_nid(self.hwnd, self.hicon, tip);
            nid.uFlags = NIF_TIP;
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
}

impl Drop for TrayHost {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER_FRAME_ID);
            let _ = KillTimer(self.hwnd, TIMER_WATCHER_ID);
            let _ = WTSUnRegisterSessionNotification(self.hwnd);

            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);

            let ctx_ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut TrayContext;
            if !ctx_ptr.is_null() {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ctx_ptr));
            }
            let _ = DestroyWindow(self.hwnd);
            if !self.hicon.0.is_null() {
                let _ = DestroyIcon(self.hicon);
            }
        }
    }
}

unsafe fn build_nid(hwnd: HWND, hicon: HICON, tip: &str) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAYICON,
        hIcon: hicon,
        ..Default::default()
    };
    let wide = to_wide(tip);
    let n = wide.len().min(nid.szTip.len() - 1);
    nid.szTip[..n].copy_from_slice(&wide[..n]);
    nid
}

unsafe fn add_tray_icon(hwnd: HWND, hicon: HICON, tip: &str) {
    let nid = build_nid(hwnd, hicon, tip);
    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ctx_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayContext;
    if !ctx_ptr.is_null() {
        let ctx = &*ctx_ptr;

        if msg == ctx.taskbar_created_msg && ctx.taskbar_created_msg != 0 {
            add_tray_icon(hwnd, ctx.hicon, "Aura Paper");
            (ctx.callback)(PlatformEvent::TaskbarCreated);
            return LRESULT(0);
        }

        match msg {
            WM_TIMER => {
                if wparam.0 == TIMER_FRAME_ID {
                    (ctx.callback)(PlatformEvent::FrameTick);
                } else if wparam.0 == TIMER_WATCHER_ID {
                    (ctx.callback)(PlatformEvent::WatcherTick);
                }
                return LRESULT(0);
            }
            WM_DISPLAYCHANGE => {
                (ctx.callback)(PlatformEvent::DisplayChanged);
                return LRESULT(0);
            }
            WM_WTSSESSION_CHANGE => {
                if wparam.0 == WTS_SESSION_LOCK_CODE {
                    (ctx.callback)(PlatformEvent::SessionLocked(true));
                } else if wparam.0 == WTS_SESSION_UNLOCK_CODE {
                    (ctx.callback)(PlatformEvent::SessionLocked(false));
                }
                return LRESULT(0);
            }
            WM_TRAYICON => {
                let mouse_msg = (lparam.0 & 0xFFFF) as u32;
                if mouse_msg == WM_LBUTTONUP || mouse_msg == WM_LBUTTONDBLCLK {
                    (ctx.callback)(PlatformEvent::OpenUi);
                } else if mouse_msg == WM_RBUTTONUP {
                    show_context_menu(hwnd, ctx);
                }
                return LRESULT(0);
            }
            WM_COMMAND => {
                let id = wparam.0 & 0xFFFF;
                match id {
                    CMD_OPEN => (ctx.callback)(PlatformEvent::OpenUi),
                    CMD_TOGGLE_PAUSE => (ctx.callback)(PlatformEvent::TogglePause),
                    CMD_TOGGLE_MUTE => (ctx.callback)(PlatformEvent::ToggleMute),
                    CMD_TOGGLE_STARTUP => (ctx.callback)(PlatformEvent::ToggleStartup),
                    CMD_QUIT => (ctx.callback)(PlatformEvent::Quit),
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                return LRESULT(0);
            }
            _ => {}
        }
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn show_context_menu(hwnd: HWND, ctx: &TrayContext) {
    let snap = (ctx.state_fn)();
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };

    let open_txt = to_wide("Open Aura Paper");
    let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN, PCWSTR(open_txt.as_ptr()));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

    if snap.has_live {
        let pause_txt = to_wide(if snap.paused {
            "Resume Live Wallpaper"
        } else {
            "Pause Live Wallpaper"
        });
        let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE_PAUSE, PCWSTR(pause_txt.as_ptr()));

        let mute_txt = to_wide("Mute Audio");
        let mute_flags = MF_STRING | if snap.muted { MF_CHECKED } else { MF_UNCHECKED };
        let _ = AppendMenuW(menu, mute_flags, CMD_TOGGLE_MUTE, PCWSTR(mute_txt.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    }

    let startup_txt = to_wide("Launch on Windows Startup");
    let startup_flags = MF_STRING | if snap.startup { MF_CHECKED } else { MF_UNCHECKED };
    let _ = AppendMenuW(
        menu,
        startup_flags,
        CMD_TOGGLE_STARTUP,
        PCWSTR(startup_txt.as_ptr()),
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

    let quit_txt = to_wide("Quit Aura Paper");
    let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, PCWSTR(quit_txt.as_ptr()));

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);

    let cmd = TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
        pt.x,
        pt.y,
        0,
        hwnd,
        None,
    );
    if cmd.0 > 0 {
        let _ = PostMessageW(hwnd, WM_COMMAND, WPARAM(cmd.0 as usize), LPARAM(0));
    }
    let _ = DestroyMenu(menu);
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
            let mut r = 2.0 + grad * 13.0;
            let mut g = 4.0 + grad * 57.0;
            let mut b = 3.0 + grad * 43.0;

            let rim_dist = (dist + 0.055).abs();
            if rim_dist < 0.018 {
                let rim = 1.0 - (rim_dist / 0.018);
                r = r * (1.0 - rim * 0.7) + 201.0 * rim * 0.7;
                g = g * (1.0 - rim * 0.7) + 166.0 * rim * 0.7;
                b = b * (1.0 - rim * 0.7) + 70.0 * rim * 0.7;
            }

            let ax = fx - 0.5;
            let ay = fy - 0.5;
            let top_y = -0.24;
            let bot_y = 0.23;
            let half_span = 0.22;
            let stroke = 0.048;

            if ay >= top_y - 0.02 && ay <= bot_y + 0.02 {
                let t = ((ay - top_y) / (bot_y - top_y)).clamp(0.0, 1.0);
                let leg_x = t * half_span;
                let d_leg = (ax + leg_x).abs().min((ax - leg_x).abs());
                if d_leg < stroke {
                    let k = ((stroke - d_leg) / (stroke * 0.45)).clamp(0.0, 1.0);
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

            let bar_y = 0.085;
            if (ay - bar_y).abs() < 0.032 && ax.abs() < 0.135 {
                let k = ((0.032 - (ay - bar_y).abs()) / 0.016).clamp(0.0, 1.0);
                r = r * (1.0 - k) + 201.0 * k;
                g = g * (1.0 - k) + 166.0 * k;
                b = b * (1.0 - k) + 70.0 * k;
            }

            let idx = ((y * size + x) * 4) as usize;
            rgba[idx] = r.clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = g.clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = b.clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = (alpha * 255.0) as u8;
        }
    }
    rgba
}

fn create_aurapaper_icon() -> HICON {
    const SIZE: i32 = 32;
    let rgba = generate_icon_rgba(SIZE);
    let mut pixels = vec![0u32; (SIZE * SIZE) as usize];
    for (i, px) in rgba.as_chunks::<4>().0.iter().enumerate() {
        pixels[i] = ((px[3] as u32) << 24)
            | ((px[0] as u32) << 16)
            | ((px[1] as u32) << 8)
            | (px[2] as u32);
    }

    unsafe {
        let hdc = CreateCompatibleDC(None);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(hbm_color) = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(hdc);
            return HICON::default();
        };

        if !bits.is_null() {
            std::ptr::copy_nonoverlapping(
                pixels.as_ptr() as *const u8,
                bits as *mut u8,
                pixels.len() * 4,
            );
        }

        let mask = vec![0u8; ((SIZE * SIZE) / 8) as usize];
        let hbm_mask = CreateBitmap(SIZE, SIZE, 1, 1, Some(mask.as_ptr() as *const _));

        let ii = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let icon = CreateIconIndirect(&ii).unwrap_or_default();

        let _ = DeleteObject(hbm_color);
        let _ = DeleteObject(hbm_mask);
        let _ = DeleteDC(hdc);
        icon
    }
}
