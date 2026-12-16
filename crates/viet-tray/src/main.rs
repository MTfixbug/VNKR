#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Pure Win32 System Tray companion for VNKR (`vnkr-tray.exe`).

mod autostart;
mod format;
mod settings_ui;

use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};

use viet_config::{AppConfig, CONFIG_RELOAD_EVENT_NAME};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, COLORREF, ERROR_ALREADY_EXISTS, HANDLE, HINSTANCE, HWND,
    LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    DrawTextW, SelectObject, SetBkColor, SetBkMode, SetTextColor, ANTIALIASED_QUALITY,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FW_BOLD, HBITMAP, OPAQUE,
    OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, ResetEvent, SetEvent};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, ChangeWindowMessageFilterEx, CreateIconIndirect, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyIcon, DestroyMenu, DispatchMessageW, GetCursorPos, IsDialogMessageW,
    KillTimer, LoadIconW, LoadImageW, PostQuitMessage, RegisterClassW, SetForegroundWindow,
    SetTimer, TrackPopupMenu, TranslateMessage, HICON, HMENU, ICONINFO, IDI_APPLICATION,
    IMAGE_ICON, LR_DEFAULTSIZE, LR_LOADFROMFILE, MF_SEPARATOR, MF_STRING, MSG, MSGFLT_ALLOW,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_COMMAND, WM_DESTROY,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
};

const TRAY_CLASS: &str = "VNKRTrayClass";
const TRAY_MUTEX: &str = "Local\\VNKR_TrayMutex";
const WM_TRAY_ICON: u32 = WM_APP + 1;
const WM_APP_MODE_CHANGED: u32 = WM_APP + 101;

const ID_MENU_SETTINGS: usize = 2001;
const ID_MENU_OPEN_DIR: usize = 2002;
const ID_MENU_EXIT: usize = 2003;
const TIMER_RESET_RELOAD_EVENT: usize = 3001;

static WINDOW_ICON_HANDLE: AtomicIsize = AtomicIsize::new(0);
static BADGE_VI_ICON: AtomicIsize = AtomicIsize::new(0);
static BADGE_EN_ICON: AtomicIsize = AtomicIsize::new(0);
static RELOAD_EVENT_HANDLE: AtomicIsize = AtomicIsize::new(0);
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_tip(dst: &mut [u16; 128], tip: &str) {
    dst.fill(0);
    for (i, u) in tip.encode_utf16().take(127).enumerate() {
        dst[i] = u;
    }
}

fn load_app_icon(hinst: HINSTANCE) -> HICON {
    let res_id = PCWSTR(std::ptr::without_provenance::<u16>(1));
    if let Ok(icon) = unsafe { LoadIconW(hinst, res_id) } {
        if !icon.0.is_null() {
            return icon;
        }
    }

    let mut buf = vec![0u16; 1024];
    let len = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
    if len > 0 {
        let exe_path = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
        if let Some(ico_path) = exe_path.parent().map(|p| p.join("logo.ico")) {
            if ico_path.exists() {
                let w = to_wide_nul(&ico_path.to_string_lossy());
                if let Ok(h) = unsafe {
                    LoadImageW(
                        None,
                        PCWSTR(w.as_ptr()),
                        IMAGE_ICON,
                        0,
                        0,
                        LR_LOADFROMFILE | LR_DEFAULTSIZE,
                    )
                } {
                    if !h.0.is_null() {
                        return HICON(h.0);
                    }
                }
            }
        }
    }

    unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default()
}

/// Generate a crisp centered `32×32` rounded-square badge icon (`V` or `E`) for the Windows tray.
fn create_balanced_badge_icon(mode_vi: bool) -> Option<HICON> {
    const SIZE: i32 = 32;
    let (bg_r, bg_g, bg_b): (u8, u8, u8) = if mode_vi {
        (0xC8, 0x4B, 0x31) // #C84B31
    } else {
        (0x33, 0x41, 0x55) // #334155
    };
    let letter = if mode_vi { "V" } else { "E" };

    unsafe {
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

        let mut glyph_bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let glyph_bmp = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut glyph_bits, None, 0).ok()?;
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() || glyph_bits.is_null() {
            let _ = DeleteObject(glyph_bmp);
            if !hdc.is_invalid() {
                let _ = DeleteDC(hdc);
            }
            return None;
        }

        let old_bmp = SelectObject(hdc, glyph_bmp);
        std::ptr::write_bytes(glyph_bits as *mut u32, 0, (SIZE * SIZE) as usize);

        let face = to_wide_nul("Segoe UI");
        let font = CreateFontW(
            -21,
            0,
            0,
            0,
            FW_BOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            ANTIALIASED_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            PCWSTR(face.as_ptr()),
        );
        let old_font = SelectObject(hdc, font);
        let _ = SetBkMode(hdc, OPAQUE);
        let _ = SetBkColor(hdc, COLORREF(0x0000_0000));
        let _ = SetTextColor(hdc, COLORREF(0x00FF_FFFF));
        let mut rc = RECT {
            left: 0,
            top: -1,
            right: SIZE,
            bottom: SIZE - 1,
        };
        let mut txt: Vec<u16> = letter.encode_utf16().collect();
        let _ = DrawTextW(hdc, &mut txt, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(hdc, old_font);
        let _ = DeleteObject(font);
        SelectObject(hdc, old_bmp);
        let _ = DeleteDC(hdc);

        let mut out_bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let out_bmp = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut out_bits, None, 0).ok()?;
        if out_bits.is_null() {
            let _ = DeleteObject(glyph_bmp);
            let _ = DeleteObject(out_bmp);
            return None;
        }

        let src = std::slice::from_raw_parts(glyph_bits as *const u32, (SIZE * SIZE) as usize);
        let dst = std::slice::from_raw_parts_mut(out_bits as *mut u32, (SIZE * SIZE) as usize);

        let half = 13.5f32;
        let radius = 5.5f32;
        for y in 0..SIZE {
            for x in 0..SIZE {
                let idx = (y * SIZE + x) as usize;
                let px = (x as f32) + 0.5 - 16.0;
                let py = (y as f32) + 0.5 - 16.0;
                let qx = px.abs() - (half - radius);
                let qy = py.abs() - (half - radius);
                let outside = qx.max(0.0).hypot(qy.max(0.0));
                let inside = qx.max(qy).min(0.0);
                let dist = outside + inside - radius;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    dst[idx] = 0;
                    continue;
                }
                let g_cov = (((src[idx] >> 8) & 0xFF) as f32) / 255.0;
                let r = (bg_r as f32 + (255.0 - bg_r as f32) * g_cov).round() as u32;
                let g = (bg_g as f32 + (255.0 - bg_g as f32) * g_cov).round() as u32;
                let b = (bg_b as f32 + (255.0 - bg_b as f32) * g_cov).round() as u32;
                let a = (cov * 255.0).round() as u32;
                let pr = (r * a + 127) / 255;
                let pg = (g * a + 127) / 255;
                let pb = (b * a + 127) / 255;
                dst[idx] = (a << 24) | (pr << 16) | (pg << 8) | pb;
            }
        }

        let mask_bmp: HBITMAP = CreateBitmap(SIZE, SIZE, 1, 1, None);
        let ii = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: out_bmp,
        };
        let hicon = CreateIconIndirect(&ii).ok();
        let _ = DeleteObject(mask_bmp);
        let _ = DeleteObject(out_bmp);
        let _ = DeleteObject(glyph_bmp);
        hicon
    }
}

fn current_tray_icon(mode_vi: bool) -> HICON {
    let raw = if mode_vi {
        BADGE_VI_ICON.load(Ordering::Relaxed)
    } else {
        BADGE_EN_ICON.load(Ordering::Relaxed)
    };
    if raw != 0 {
        HICON(raw as *mut _)
    } else {
        HICON(WINDOW_ICON_HANDLE.load(Ordering::Relaxed) as *mut _)
    }
}

fn update_tray_icon(hwnd: HWND, action: windows::Win32::UI::Shell::NOTIFY_ICON_MESSAGE, mode_vi: bool) {
    let icon = current_tray_icon(mode_vi);
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_ICON,
        hIcon: icon,
        ..Default::default()
    };
    let tip = if mode_vi {
        "VNKR 1.6.5 — Tiếng Việt (Telex)"
    } else {
        "VNKR 1.6.5 — English"
    };
    copy_tip(&mut nid.szTip, tip);
    unsafe {
        let _ = Shell_NotifyIconW(action, &nid);
    }
}

pub fn signal_config_reload() {
    let raw = RELOAD_EVENT_HANDLE.load(Ordering::Relaxed);
    let hwnd_raw = MAIN_HWND.load(Ordering::Relaxed);
    if raw != 0 {
        unsafe {
            let _ = SetEvent(HANDLE(raw as *mut _));
        }
        if hwnd_raw != 0 {
            unsafe {
                let _ = SetTimer(HWND(hwnd_raw as *mut _), TIMER_RESET_RELOAD_EVENT, 350, None);
            }
        }
    }
}

fn show_context_menu(hwnd: HWND) {
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
        return;
    };
    let m_settings = to_wide_nul("Cài đặt VNKR...");
    let m_dir = to_wide_nul("Mở thư mục cấu hình && Log");
    let m_exit = to_wide_nul("Thoát");

    unsafe {
        let _ = AppendMenuW(menu, MF_STRING, ID_MENU_SETTINGS, PCWSTR(m_settings.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, ID_MENU_OPEN_DIR, PCWSTR(m_dir.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_MENU_EXIT, PCWSTR(m_exit.as_ptr()));

        let mut pt = windows::Win32::Foundation::POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY_ICON => {
            let ev = (lparam.0 as u32) & 0xFFFF;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                let icon = HICON(WINDOW_ICON_HANDLE.load(Ordering::Relaxed) as *mut _);
                settings_ui::show_settings_window(icon);
            } else if ev == WM_RBUTTONUP {
                show_context_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_APP_MODE_CHANGED => {
            let is_vi = wparam.0 != 0;
            update_tray_icon(hwnd, NIM_MODIFY, is_vi);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_RESET_RELOAD_EVENT {
                let _ = KillTimer(hwnd, TIMER_RESET_RELOAD_EVENT);
                let raw = RELOAD_EVENT_HANDLE.load(Ordering::Relaxed);
                if raw != 0 {
                    let _ = ResetEvent(HANDLE(raw as *mut _));
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            match id {
                ID_MENU_SETTINGS => {
                    let icon = HICON(WINDOW_ICON_HANDLE.load(Ordering::Relaxed) as *mut _);
                    settings_ui::show_settings_window(icon);
                }
                ID_MENU_OPEN_DIR => settings_ui::open_data_folder(hwnd),
                ID_MENU_EXIT => {
                    update_tray_icon(hwnd, NIM_DELETE, true);
                    PostQuitMessage(0);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            update_tray_icon(hwnd, NIM_DELETE, true);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let mutex_w = to_wide_nul(TRAY_MUTEX);
    let mutex_handle = unsafe { CreateMutexW(None, false, PCWSTR(mutex_w.as_ptr())) }.unwrap_or_default();
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if !mutex_handle.is_invalid() && !mutex_handle.0.is_null() {
            unsafe {
                let _ = CloseHandle(mutex_handle);
            }
        }
        return;
    }

    let cfg = AppConfig::load_or_create_default();
    autostart::sync_auto_start(cfg.auto_start);

    let event_w = to_wide_nul(CONFIG_RELOAD_EVENT_NAME);
    if let Ok(ev) = unsafe { CreateEventW(None, true, false, PCWSTR(event_w.as_ptr())) } {
        RELOAD_EVENT_HANDLE.store(ev.0 as isize, Ordering::Relaxed);
    }

    let hinst: HINSTANCE = unsafe { GetModuleHandleW(None) }.unwrap_or_default().into();
    let icon = load_app_icon(hinst);
    WINDOW_ICON_HANDLE.store(icon.0 as isize, Ordering::Relaxed);

    if let Some(vi_ico) = create_balanced_badge_icon(true) {
        BADGE_VI_ICON.store(vi_ico.0 as isize, Ordering::Relaxed);
    }
    if let Some(en_ico) = create_balanced_badge_icon(false) {
        BADGE_EN_ICON.store(en_ico.0 as isize, Ordering::Relaxed);
    }

    let cls_w = to_wide_nul(TRAY_CLASS);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(tray_wnd_proc),
        hInstance: hinst,
        hIcon: icon,
        lpszClassName: PCWSTR(cls_w.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let title_w = to_wide_nul("VNKR Tray");
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(cls_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND::default(),
            HMENU::default(),
            hinst,
            None,
        )
    }
    .unwrap_or_default();

    if !hwnd.0.is_null() {
        MAIN_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
        unsafe {
            let _ = ChangeWindowMessageFilterEx(hwnd, WM_APP_MODE_CHANGED, MSGFLT_ALLOW, None);
        }
        update_tray_icon(hwnd, NIM_ADD, cfg.enabled);
        if std::env::args().skip(1).any(|a| a.eq_ignore_ascii_case("--open-settings")) {
            settings_ui::show_settings_window(icon);
        }

        let mut msg = MSG::default();
        while unsafe { windows::Win32::UI::WindowsAndMessaging::GetMessageW(&mut msg, HWND::default(), 0, 0) }.as_bool() {
            let settings = settings_ui::settings_hwnd();
            if settings.0.is_null() || !unsafe { IsDialogMessageW(settings, &msg) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }

    let ev_raw = RELOAD_EVENT_HANDLE.swap(0, Ordering::Relaxed);
    if ev_raw != 0 {
        unsafe {
            let _ = CloseHandle(HANDLE(ev_raw as *mut _));
        }
    }
    for atom in [&BADGE_VI_ICON, &BADGE_EN_ICON, &WINDOW_ICON_HANDLE] {
        let raw = atom.swap(0, Ordering::Relaxed);
        if raw != 0 {
            unsafe {
                let _ = DestroyIcon(HICON(raw as *mut _));
            }
        }
    }
    if !mutex_handle.is_invalid() && !mutex_handle.0.is_null() {
        unsafe {
            let _ = CloseHandle(mutex_handle);
        }
    }
}
