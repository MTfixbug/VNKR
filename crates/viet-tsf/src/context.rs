//! Lightweight host-process, focus-context, password detection, and tray/config IPC helpers.
//!
//! Designed so ZERO heavy I/O or cross-process UIA blocking ever runs on keystrokes.

use std::path::PathBuf;

use viet_config::{config_path, AppConfig, ConfigWatcher, CONFIG_RELOAD_EVENT_NAME};
use viet_engine::LangMode;
use windows::core::{PCWSTR, VARIANT};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Threading::{OpenEventW, SYNCHRONIZATION_ACCESS_RIGHTS, WaitForSingleObject};
use windows::Win32::UI::TextServices::{
    ITfCompartmentMgr, ITfContext, GUID_COMPARTMENT_EMPTYCONTEXT,
    GUID_COMPARTMENT_KEYBOARD_DISABLED, TS_SD_READONLY,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, GetGUIThreadInfo, GetWindowLongW, GetWindowTextW,
    PostMessageW, GUITHREADINFO, GWL_STYLE,
};

use crate::guids::{
    TRAY_WINDOW_CLASS, WM_APP_MODE_CHANGED, WM_APP_PROOFREAD_TOAST, WM_APP_RUN_PROOFREAD,
};

const ES_PASSWORD_STYLE: i32 = 0x0020;

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Resolve the current host process executable name (lowercase, e.g., `"notepad.exe"`, `"code.exe"`).
pub fn current_process_exe() -> String {
    let mut buf = vec![0u16; 1024];
    let len = unsafe { GetModuleFileNameW(HMODULE::default(), &mut buf) } as usize;
    if len == 0 {
        return String::from("unknown.exe");
    }
    let path_str = String::from_utf16_lossy(&buf[..len]);
    PathBuf::from(path_str)
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| String::from("unknown.exe"))
}

/// Read foreground window title cleanly (no blocking UIA).
pub fn foreground_window_title() -> Option<String> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return None;
    }
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
    if len == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len]))
}

/// Returns the current foreground window handle as `isize` for focus-change tracking.
pub fn foreground_hwnd_raw() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

/// Parse an explicit domain/host token if present in a window title (e.g., `"github.com - Chrome"`).
pub fn extract_domain_from_title(title: &str) -> Option<String> {
    for raw_tok in title.split(|c: char| c.is_whitespace() || matches!(c, '|' | '/' | '(' | ')' | '[' | ']')) {
        let tok = raw_tok.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-');
        if tok.eq_ignore_ascii_case("localhost") {
            return Some(String::from("localhost"));
        }
        if tok.contains('.') && tok.len() >= 4 && !tok.starts_with('.') && !tok.ends_with('.') {
            let valid = tok
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
            if valid {
                if let Some(tld) = tok.rsplit('.').next() {
                    if tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic()) {
                        return Some(tok.to_ascii_lowercase());
                    }
                }
            }
        }
    }
    None
}

fn compartment_i32(comp_mgr: &ITfCompartmentMgr, guid: &windows::core::GUID) -> Option<i32> {
    let comp = unsafe { comp_mgr.GetCompartment(guid) }.ok()?;
    let val: VARIANT = unsafe { comp.GetValue() }.ok()?;
    i32::try_from(&val).ok()
}

/// Check whether the focused TSF context or Win32 edit control is disabled or a password field.
/// Note: We intentionally do NOT reject bare `TS_SS_TRANSITORY` because classic Win32 Edit controls
/// (e.g. Notepad / Run dialog) expose transitory contexts; only read-only/no-hidden-text password
/// contexts, `ES_PASSWORD`, and disabled/empty TSF compartments are bypassed.
pub fn is_password_or_disabled_context(ctx: Option<&ITfContext>) -> bool {
    // 1. Check Win32 ES_PASSWORD style on focused window via GetFocus() and GetGUIThreadInfo().
    let focus_hwnd = unsafe { GetFocus() };
    if !focus_hwnd.0.is_null() {
        let style = unsafe { GetWindowLongW(focus_hwnd, GWL_STYLE) };
        if (style & ES_PASSWORD_STYLE) != 0 {
            return true;
        }
    }
    let mut gti = GUITHREADINFO {
        cbSize: core::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetGUIThreadInfo(0, &mut gti) }.is_ok() && !gti.hwndFocus.0.is_null() {
        let style = unsafe { GetWindowLongW(gti.hwndFocus, GWL_STYLE) };
        if (style & ES_PASSWORD_STYLE) != 0 {
            return true;
        }
    }

    // 2. Check TSF compartments & document status flags on the active context.
    if let Some(c) = ctx {
        if let Ok(status) = unsafe { c.GetStatus() } {
            if (status.dwDynamicFlags & TS_SD_READONLY) != 0 {
                return true;
            }
        }
        if let Ok(comp_mgr) = windows::core::Interface::cast::<ITfCompartmentMgr>(c) {
            if compartment_i32(&comp_mgr, &GUID_COMPARTMENT_KEYBOARD_DISABLED).unwrap_or(0) != 0 {
                return true;
            }
            if compartment_i32(&comp_mgr, &GUID_COMPARTMENT_EMPTYCONTEXT).unwrap_or(0) != 0 {
                return true;
            }
        }
    }

    false
}

/// Non-blocking fire-and-forget mode notification to `viet-tray`.
pub fn notify_tray_mode(mode: LangMode) {
    let class_w = to_wide_nul(TRAY_WINDOW_CLASS);
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(class_w.as_ptr()), PCWSTR::null()) } {
        if !hwnd.0.is_null() {
            let wp = match mode {
                LangMode::Vi => 1usize,
                LangMode::En => 0usize,
            };
            unsafe {
                let _ = PostMessageW(hwnd, WM_APP_MODE_CHANGED, WPARAM(wp), LPARAM(0));
            }
        }
    }
}

/// Request `viet-tray` to execute safe clipboard fallback selection proofread.
pub fn notify_tray_run_proofread() {
    let class_w = to_wide_nul(TRAY_WINDOW_CLASS);
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(class_w.as_ptr()), PCWSTR::null()) } {
        if !hwnd.0.is_null() {
            unsafe {
                let _ = PostMessageW(hwnd, WM_APP_RUN_PROOFREAD, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// Ask `viet-tray` to show a lightweight toast after direct TSF proofread (`unchanged` or count fixed).
pub fn notify_tray_proofread_toast(changes: usize, unchanged: bool) {
    let class_w = to_wide_nul(TRAY_WINDOW_CLASS);
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(class_w.as_ptr()), PCWSTR::null()) } {
        if !hwnd.0.is_null() {
            let lp = if unchanged { 2isize } else { 1isize };
            unsafe {
                let _ = PostMessageW(hwnd, WM_APP_PROOFREAD_TOAST, WPARAM(changes), LPARAM(lp));
            }
        }
    }
}

/// Non-blocking check whether `viet-tray` signaled `Local\VietRustIME_ConfigReload` or config mtime changed.
pub fn poll_config_reload(watcher: &mut ConfigWatcher) -> Option<AppConfig> {
    let event_w = to_wide_nul(CONFIG_RELOAD_EVENT_NAME);
    // SYNCHRONIZE (0x00100000) is sufficient for WaitForSingleObject(..., 0).
    let handle: HANDLE = unsafe {
        OpenEventW(
            SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000),
            false,
            PCWSTR(event_w.as_ptr()),
        )
    }
    .unwrap_or_default();

    let signaled = if !handle.is_invalid() && !handle.0.is_null() {
        let res = unsafe { WaitForSingleObject(handle, 0) };
        unsafe {
            let _ = CloseHandle(handle);
        }
        res == WAIT_OBJECT_0
    } else {
        false
    };

    if signaled {
        return Some(AppConfig::load_from(&config_path()));
    }
    watcher.reload_if_changed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_hint_extracted_cleanly() {
        assert_eq!(
            extract_domain_from_title("Pull Requests · github.com - Google Chrome"),
            Some("github.com".to_string())
        );
        assert_eq!(
            extract_domain_from_title("localhost - Microsoft Edge"),
            Some("localhost".to_string())
        );
        assert_eq!(extract_domain_from_title("Untitled - Notepad"), None);
    }
}
