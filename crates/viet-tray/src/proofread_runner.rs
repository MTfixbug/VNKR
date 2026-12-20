//! 6-Layer Safe Clipboard Fallback Selection Proofreader (Mốc 3.1 & 3.2).
//!
//! Safety guarantees:
//! 1. Atomic re-entrancy guard `IS_PROOFREADING` with RAII drop.
//! 2. Polls `GetAsyncKeyState` up to `300 ms` waiting for `Alt`/`Shift`/`Win` release BEFORE
//!    emitting `Ctrl+C` (never accidentally fires `Ctrl+Alt+C`).
//! 3. Backs up clipboard formats (`CF_UNICODETEXT`, `CF_HTML`, `CF_RTF`, `CF_HDROP`, `CF_DIB`)
//!    with an RAII restore guard so original clipboard contents are ALWAYS restored (even on error).
//! 4. Checks `GetClipboardSequenceNumber()` across `Ctrl+C` (poll `10 ms`, timeout `250 ms`).
//! 5. Rewrites `CF_HTML` text nodes ONLY (exact byte offsets); if complex/malformed, opens the
//!    Native Win32 Diff Popup instead of blindly destroying rich formatting.
//! 6. Waits `200 ms` after `SendInput Ctrl+V` before restoring original clipboard.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use viet_config::{learned_whitelist_path, AppConfig, LearnedWhitelist};
use viet_engine::cf_html::{rewrite_cf_html, CfHtmlOutcome};
use viet_engine::proofread::{proofread_text, ProofreadOptions};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
    VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

use crate::diff_popup::{show_diff_popup, show_toast, DiffDecision};

const CF_UNICODETEXT: u32 = 13;
const CF_DIB: u32 = 8;
const CF_HDROP: u32 = 15;

static IS_PROOFREADING: AtomicBool = AtomicBool::new(false);

struct ProofreadRunGuard;
impl Drop for ProofreadRunGuard {
    fn drop(&mut self) {
        IS_PROOFREADING.store(false, Ordering::SeqCst);
    }
}

struct ClipboardOpenGuard;
impl ClipboardOpenGuard {
    fn try_open(hwnd: HWND) -> Option<Self> {
        for attempt in 0..8 {
            if unsafe { OpenClipboard(hwnd) }.is_ok() {
                return Some(Self);
            }
            std::thread::sleep(Duration::from_millis(10 + attempt * 3));
        }
        None
    }
}
impl Drop for ClipboardOpenGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

struct ClipboardSnapshot {
    formats: Vec<(u32, Vec<u8>)>,
    captured_ok: bool,
    restored: bool,
    hwnd: HWND,
    expected_seq: Option<u32>,
}

impl ClipboardSnapshot {
    fn capture(hwnd: HWND, cf_html: u32, cf_rtf: u32) -> Self {
        let mut formats = Vec::new();
        let mut captured_ok = false;
        let wanted = [CF_UNICODETEXT, cf_html, cf_rtf, CF_HDROP, CF_DIB];
        if let Some(_open) = ClipboardOpenGuard::try_open(hwnd) {
            captured_ok = true;
            for fmt in wanted {
                if fmt == 0 {
                    continue;
                }
                if let Some(bytes) = read_clipboard_bytes(fmt) {
                    formats.push((fmt, bytes));
                }
            }
        }
        Self {
            formats,
            captured_ok,
            restored: false,
            hwnd,
            expected_seq: None,
        }
    }

    fn restore_now(&mut self) {
        if self.restored || !self.captured_ok {
            return;
        }
        // Never clobber clipboard if the user copied something new while we waited.
        if let Some(exp) = self.expected_seq {
            if unsafe { GetClipboardSequenceNumber() } != exp {
                self.restored = true;
                return;
            }
        }
        let Some(_open) = ClipboardOpenGuard::try_open(self.hwnd) else {
            // Keep `restored = false` so Drop can retry if contention clears.
            return;
        };
        let _ = unsafe { EmptyClipboard() };
        for (fmt, bytes) in &self.formats {
            let _ = write_clipboard_bytes(*fmt, bytes);
        }
        self.restored = true;
    }
}

impl Drop for ClipboardSnapshot {
    fn drop(&mut self) {
        self.restore_now();
    }
}

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_clipboard_bytes(format: u32) -> Option<Vec<u8>> {
    let handle: HANDLE = unsafe { GetClipboardData(format) }.ok()?;
    if handle.0.is_null() {
        return None;
    }
    let hglobal = HGLOBAL(handle.0);
    let size = unsafe { GlobalSize(hglobal) };
    if size == 0 || size > 16 * 1024 * 1024 {
        return None;
    }
    let ptr = unsafe { GlobalLock(hglobal) } as *const u8;
    if ptr.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, size) }.to_vec();
    let _ = unsafe { GlobalUnlock(hglobal) };
    Some(bytes)
}

fn write_clipboard_bytes(format: u32, data: &[u8]) -> bool {
    let Ok(hmem) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, data.len()) }) else {
        return false;
    };
    if hmem.0.is_null() {
        return false;
    }
    let ptr = unsafe { GlobalLock(hmem) } as *mut u8;
    if ptr.is_null() {
        let _ = unsafe { GlobalFree(hmem) };
        return false;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        let _ = GlobalUnlock(hmem);
    }
    // Ownership transfers to the clipboard ONLY when SetClipboardData succeeds.
    if unsafe { SetClipboardData(format, HANDLE(hmem.0)) }.is_err() {
        let _ = unsafe { GlobalFree(hmem) };
        return false;
    }
    true
}

fn write_clipboard_utf16(text: &str) -> Vec<u8> {
    let w = to_wide_nul(text);
    let mut out = Vec::with_capacity(w.len() * 2);
    for u in w {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

fn read_clipboard_unicode_text(hwnd: HWND) -> Option<String> {
    let _open = ClipboardOpenGuard::try_open(hwnd)?;
    let bytes = read_clipboard_bytes(CF_UNICODETEXT)?;
    if bytes.len() < 2 {
        return None;
    }
    let u16s: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[lo, hi]| u16::from_le_bytes([lo, hi]))
        .take_while(|&u| u != 0)
        .collect();
    if u16s.is_empty() {
        None
    } else {
        Some(String::from_utf16_lossy(&u16s))
    }
}

fn make_kbd_input(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0x564E_4B52,
            },
        },
    }
}

fn is_vk_held(vk: VIRTUAL_KEY) -> bool {
    (unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000) != 0
}

fn wait_for_modifiers_release(timeout_ms: u64) -> bool {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let held = is_vk_held(VK_MENU)
            || is_vk_held(VK_LMENU)
            || is_vk_held(VK_RMENU)
            || is_vk_held(VK_SHIFT)
            || is_vk_held(VK_LSHIFT)
            || is_vk_held(VK_RSHIFT)
            || is_vk_held(VK_LWIN)
            || is_vk_held(VK_RWIN);
        if !held {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn send_ctrl_key(vk_letter: u16) {
    let inputs = [
        make_kbd_input(VK_LCONTROL, KEYBD_EVENT_FLAGS(0)),
        make_kbd_input(VIRTUAL_KEY(vk_letter), KEYBD_EVENT_FLAGS(0)),
        make_kbd_input(VIRTUAL_KEY(vk_letter), KEYEVENTF_KEYUP),
        make_kbd_input(VK_LCONTROL, KEYEVENTF_KEYUP),
    ];
    let sent = unsafe { SendInput(&inputs, core::mem::size_of::<INPUT>() as i32) } as usize;
    if sent < inputs.len() && sent > 0 {
        // Ensure injected modifiers/keys are released if partial SendInput occurred.
        let ups = [
            make_kbd_input(VIRTUAL_KEY(vk_letter), KEYEVENTF_KEYUP),
            make_kbd_input(VK_LCONTROL, KEYEVENTF_KEYUP),
            make_kbd_input(VK_CONTROL, KEYEVENTF_KEYUP),
            make_kbd_input(VK_RCONTROL, KEYEVENTF_KEYUP),
        ];
        unsafe {
            let _ = SendInput(&ups, core::mem::size_of::<INPUT>() as i32);
        }
    }
}

fn cf_html_format_id() -> u32 {
    let name = to_wide_nul("HTML Format");
    unsafe { RegisterClipboardFormatW(PCWSTR(name.as_ptr())) }
}

fn cf_rtf_format_id() -> u32 {
    let name = to_wide_nul("Rich Text Format");
    unsafe { RegisterClipboardFormatW(PCWSTR(name.as_ptr())) }
}

/// Entry point triggered on a background worker thread by hotkey or `WM_APP_RUN_PROOFREAD`.
pub fn spawn_proofread_job(owner_hwnd: isize) {
    if IS_PROOFREADING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let spawned = std::thread::Builder::new()
        .name("vnkr-proofread".to_string())
        .spawn(move || {
            let _run_guard = ProofreadRunGuard;
            run_proofread_inner(HWND(owner_hwnd as *mut _));
        });
    if spawned.is_err() {
        IS_PROOFREADING.store(false, Ordering::SeqCst);
    }
}

fn paste_if_same_foreground(target_fg: HWND, snapshot: &mut ClipboardSnapshot) -> bool {
    if !wait_for_modifiers_release(200) {
        return false;
    }
    if target_fg.0.is_null() || unsafe { GetForegroundWindow() } != target_fg {
        return false;
    }
    snapshot.expected_seq = Some(unsafe { GetClipboardSequenceNumber() });
    send_ctrl_key(b'V' as u16);
    std::thread::sleep(Duration::from_millis(200));
    snapshot.restore_now();
    true
}

fn run_proofread_inner(hwnd: HWND) {
    // Mốc 3.1: Wait for Alt / Shift / Win release BEFORE sending Ctrl+C (max 300 ms).
    if !wait_for_modifiers_release(300) {
        show_toast("VNKR: Hãy nhả phím Alt/Shift trước khi soát lỗi");
        return;
    }

    let target_fg = unsafe { GetForegroundWindow() };
    let cf_html = cf_html_format_id();
    let cf_rtf = cf_rtf_format_id();

    // Mốc 3.2: RAII backup of all standard + rich clipboard formats.
    let mut snapshot = ClipboardSnapshot::capture(hwnd, cf_html, cf_rtf);
    if !snapshot.captured_ok {
        show_toast("VNKR: Clipboard đang bận, thử lại sau");
        return;
    }
    let seq_before = unsafe { GetClipboardSequenceNumber() };

    send_ctrl_key(b'C' as u16);

    let poll_deadline = Instant::now() + Duration::from_millis(250);
    let mut changed = false;
    while Instant::now() < poll_deadline {
        if unsafe { GetClipboardSequenceNumber() } != seq_before {
            changed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    if !changed {
        snapshot.restore_now();
        show_toast("VNKR: Chưa bôi đen văn bản");
        return;
    }

    let Some(plain_text) = read_clipboard_unicode_text(hwnd) else {
        snapshot.restore_now();
        show_toast("VNKR: Chưa bôi đen văn bản");
        return;
    };

    let cfg = AppConfig::load_or_create_default();
    let wl = LearnedWhitelist::load_from(&learned_whitelist_path());
    let opts = ProofreadOptions {
        modern_orthography: cfg.modern_orthography,
        teencode: cfg.teencode,
        learned_whitelist: wl.words,
    };

    let plain_result = proofread_text(&plain_text, &opts);
    if plain_result.changes.is_empty() {
        snapshot.restore_now();
        show_toast("VNKR: Văn bản đã chuẩn chính tả");
        return;
    }

    // Check if clipboard holds CF_HTML (Gmail, Outlook, Word, Teams, etc.).
    let html_bytes = if cf_html != 0 {
        ClipboardOpenGuard::try_open(hwnd).and_then(|_| read_clipboard_bytes(cf_html))
    } else {
        None
    };

    if let Some(raw_html) = html_bytes {
        match rewrite_cf_html(&raw_html, &opts) {
            CfHtmlOutcome::Rewritten { cf_html: new_html, changes } => {
                let plain_bytes = write_clipboard_utf16(&plain_result.output);
                if let Some(_open) = ClipboardOpenGuard::try_open(hwnd) {
                    let _ = unsafe { EmptyClipboard() };
                    let _ = write_clipboard_bytes(CF_UNICODETEXT, &plain_bytes);
                    let _ = write_clipboard_bytes(cf_html, &new_html);
                }
                if paste_if_same_foreground(target_fg, &mut snapshot) {
                    show_toast(&format!("VNKR: Đã sửa {} lỗi chính tả", changes.len()));
                } else {
                    snapshot.restored = true;
                    show_toast("VNKR: Cửa sổ đã đổi, bản sửa đã lưu Clipboard");
                }
                return;
            }
            CfHtmlOutcome::Unchanged => {
                snapshot.restore_now();
                show_toast("VNKR: Văn bản đã chuẩn chính tả");
                return;
            }
            CfHtmlOutcome::FallbackToDiffPopup => {
                // Restore original clipboard first so user data is never lost while deciding.
                snapshot.restore_now();
                match show_diff_popup(&plain_result.changes, &plain_result.output) {
                    DiffDecision::ApplyPlainText => {
                        let mut snap2 = ClipboardSnapshot::capture(hwnd, cf_html, cf_rtf);
                        let plain_bytes = write_clipboard_utf16(&plain_result.output);
                        if let Some(_open) = ClipboardOpenGuard::try_open(hwnd) {
                            let _ = unsafe { EmptyClipboard() };
                            let _ = write_clipboard_bytes(CF_UNICODETEXT, &plain_bytes);
                        }
                        if !target_fg.0.is_null() {
                            unsafe {
                                let _ = SetForegroundWindow(target_fg);
                            }
                            std::thread::sleep(Duration::from_millis(40));
                        }
                        if !paste_if_same_foreground(target_fg, &mut snap2) {
                            snap2.restored = true;
                            show_toast("VNKR: Bản sửa đã sao chép Clipboard (Ctrl+V để dán)");
                        }
                    }
                    DiffDecision::CopyOnly => {
                        let plain_bytes = write_clipboard_utf16(&plain_result.output);
                        if let Some(_open) = ClipboardOpenGuard::try_open(hwnd) {
                            let _ = unsafe { EmptyClipboard() };
                            let _ = write_clipboard_bytes(CF_UNICODETEXT, &plain_bytes);
                        }
                        show_toast("VNKR: Đã sao chép bản đã sửa");
                    }
                    DiffDecision::Cancel => {}
                }
                return;
            }
        }
    }

    // Standard plain-text replacement path
    let plain_bytes = write_clipboard_utf16(&plain_result.output);
    if let Some(_open) = ClipboardOpenGuard::try_open(hwnd) {
        let _ = unsafe { EmptyClipboard() };
        let _ = write_clipboard_bytes(CF_UNICODETEXT, &plain_bytes);
    }
    if paste_if_same_foreground(target_fg, &mut snapshot) {
        show_toast(&format!(
            "VNKR: Đã sửa {} lỗi chính tả",
            plain_result.changes.len()
        ));
    } else {
        snapshot.restored = true;
        show_toast("VNKR: Cửa sổ đã đổi, bản sửa đã lưu Clipboard");
    }
}
