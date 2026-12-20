//! Pure Win32 Native Toast notification & Diff Popup for Selection Proofread (Mốc 3.2 & 3.5).

use std::sync::atomic::{AtomicIsize, AtomicU8, Ordering};
use std::sync::Mutex;

use viet_engine::proofread::WordChange;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FF_DONTCARE,
    FW_NORMAL, FW_SEMIBOLD, HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetSystemMetrics, KillTimer, PostMessageW, PostQuitMessage, RegisterClassW, SendMessageW,
    SetForegroundWindow, SetTimer, ShowWindow, TranslateMessage, ES_MULTILINE, ES_READONLY, HMENU,
    MSG, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_PAINT, WM_SETFONT, WM_TIMER, WNDCLASSW, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_SYSMENU, WS_VISIBLE,
    WS_VSCROLL,
};

const TOAST_CLASS: &str = "VNKRProofreadToastClass";
const DIFF_CLASS: &str = "VNKRProofreadDiffClass";

const ID_BTN_APPLY_PLAIN: i32 = 301;
const ID_BTN_COPY_FIXED: i32 = 302;
const ID_BTN_CANCEL: i32 = 303;
const TIMER_TOAST_CLOSE: usize = 5001;

static TOAST_MSG: Mutex<String> = Mutex::new(String::new());
static TOAST_HWND: AtomicIsize = AtomicIsize::new(0);
static DIFF_CHOICE: AtomicU8 = AtomicU8::new(0); // 0=cancel, 1=apply_plain, 2=copy_only
static DIFF_HWND: AtomicIsize = AtomicIsize::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffDecision {
    Cancel,
    ApplyPlainText,
    CopyOnly,
}

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn make_font(height: i32, bold: bool) -> HFONT {
    let face = to_wide_nul("Segoe UI");
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            if bold { FW_SEMIBOLD.0 } else { FW_NORMAL.0 } as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            PCWSTR(face.as_ptr()),
        )
    }
}

unsafe extern "system" fn toast_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let bg = CreateSolidBrush(COLORREF(0x002B_201A));
            FillRect(hdc, &ps.rcPaint, bg);
            let _ = DeleteObject(bg);
            let font = make_font(-14, false);
            let old = SelectObject(hdc, font);
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(0x00FF_FFFF));
            let text = TOAST_MSG.lock().map(|g| g.clone()).unwrap_or_default();
            let mut wide: Vec<u16> = text.encode_utf16().collect();
            let mut rc = RECT {
                left: ps.rcPaint.left + 12,
                top: ps.rcPaint.top,
                right: ps.rcPaint.right - 12,
                bottom: ps.rcPaint.bottom,
            };
            let _ = DrawTextW(hdc, &mut wide, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            SelectObject(hdc, old);
            let _ = DeleteObject(font);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_TOAST_CLOSE {
                let _ = KillTimer(hwnd, TIMER_TOAST_CLOSE);
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            TOAST_HWND.store(0, Ordering::Relaxed);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Non-intrusive, non-focus-stealing Win32 toast shown briefly near bottom-right corner.
pub fn show_toast(message: &str) {
    let msg = message.to_string();
    std::thread::spawn(move || {
        let prev = TOAST_HWND.swap(0, Ordering::Relaxed);
        if prev != 0 {
            // Post WM_CLOSE to owning thread — never call cross-thread DestroyWindow.
            unsafe {
                let _ = PostMessageW(HWND(prev as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        if let Ok(mut g) = TOAST_MSG.lock() {
            *g = msg;
        }
        let hinst = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
        let cls = to_wide_nul(TOAST_CLASS);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(toast_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }

        let w = 310;
        let h = 42;
        let sx = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let sy = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        let x = (sx - w - 24).max(20);
        let y = (sy - h - 72).max(20);

        let title = to_wide_nul("VNKR Toast");
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                PCWSTR(cls.as_ptr()),
                PCWSTR(title.as_ptr()),
                WINDOW_STYLE(WS_BORDER.0),
                x,
                y,
                w,
                h,
                HWND::default(),
                HMENU::default(),
                hinst,
                None,
            )
        }
        .unwrap_or_default();

        if !hwnd.0.is_null() {
            TOAST_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = SetTimer(hwnd, TIMER_TOAST_CLOSE, 1_800, None);
            }
            let mut m = MSG::default();
            while unsafe { GetMessageW(&mut m, HWND::default(), 0, 0) }.0 > 0 {
                unsafe {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
    });
}

unsafe extern "system" fn diff_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            match id {
                ID_BTN_APPLY_PLAIN => {
                    DIFF_CHOICE.store(1, Ordering::Relaxed);
                    let _ = DestroyWindow(hwnd);
                }
                ID_BTN_COPY_FIXED => {
                    DIFF_CHOICE.store(2, Ordering::Relaxed);
                    let _ = DestroyWindow(hwnd);
                }
                ID_BTN_CANCEL => {
                    DIFF_CHOICE.store(0, Ordering::Relaxed);
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let bg = CreateSolidBrush(COLORREF(0x00F9_F7F6));
            FillRect(hdc, &ps.rcPaint, bg);
            let _ = DeleteObject(bg);
            let font = make_font(-14, true);
            let old = SelectObject(hdc, font);
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, COLORREF(0x002C_201A));
            let mut hdr: Vec<u16> =
                "Nội dung có định dạng HTML phức tạp. VNKR không ghi đè mù để giữ nguyên định dạng."
                    .encode_utf16()
                    .collect();
            let mut rc = RECT {
                left: 16,
                top: 12,
                right: 484,
                bottom: 52,
            };
            let _ = DrawTextW(hdc, &mut hdr, &mut rc, DT_LEFT | DT_WORDBREAK);
            SelectObject(hdc, old);
            let _ = DeleteObject(font);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CLOSE => {
            DIFF_CHOICE.store(0, Ordering::Relaxed);
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            DIFF_HWND.store(0, Ordering::Relaxed);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Modal Win32 Native Diff Popup shown when `CF_HTML` is too complex to rewrite safely in-place.
pub fn show_diff_popup(changes: &[WordChange], corrected_preview: &str) -> DiffDecision {
    DIFF_CHOICE.store(0, Ordering::Relaxed);
    let hinst = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
    let cls = to_wide_nul(DIFF_CLASS);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(diff_wnd_proc),
        hInstance: hinst.into(),
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let w = 516;
    let h = 340;
    let sx = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let sy = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let x = ((sx - w) / 2).max(20);
    let y = ((sy - h) / 2).max(20);

    let title = to_wide_nul("VNKR — Xem trước sửa chính tả");
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST,
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_VISIBLE.0),
            x,
            y,
            w,
            h,
            HWND::default(),
            HMENU::default(),
            hinst,
            None,
        )
    }
    .unwrap_or_default();

    if hwnd.0.is_null() {
        return DiffDecision::Cancel;
    }
    DIFF_HWND.store(hwnd.0 as isize, Ordering::Relaxed);

    let font = make_font(-14, false);
    let mut summary = String::new();
    for ch in changes.iter().take(40) {
        summary.push_str(&format!("• {}  →  {}\r\n", ch.original, ch.corrected));
    }
    if changes.len() > 40 {
        summary.push_str(&format!("... (+{} lỗi nữa)\r\n", changes.len() - 40));
    }
    summary.push_str("\r\n--- Bản đã sửa ---\r\n");
    summary.push_str(corrected_preview);

    let edit_cls = to_wide_nul("EDIT");
    let edit_txt = to_wide_nul(&summary);
    let edit = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(edit_cls.as_ptr()),
            PCWSTR(edit_txt.as_ptr()),
            WINDOW_STYLE(
                WS_CHILD.0
                    | WS_VISIBLE.0
                    | WS_BORDER.0
                    | WS_VSCROLL.0
                    | (ES_MULTILINE as u32)
                    | (ES_READONLY as u32),
            ),
            16,
            58,
            468,
            190,
            hwnd,
            HMENU::default(),
            hinst,
            None,
        )
    }
    .unwrap_or_default();
    if !edit.0.is_null() {
        unsafe {
            let _ = SendMessageW(edit, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        }
    }

    let btn_cls = to_wide_nul("BUTTON");
    for (id, label, bx, bw) in [
        (ID_BTN_APPLY_PLAIN, "Áp dụng văn bản thuần", 16, 178),
        (ID_BTN_COPY_FIXED, "Sao chép bản đã sửa", 204, 168),
        (ID_BTN_CANCEL, "Hủy", 382, 102),
    ] {
        let lbl = to_wide_nul(label);
        let btn = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(btn_cls.as_ptr()),
                PCWSTR(lbl.as_ptr()),
                WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0),
                bx,
                260,
                bw,
                34,
                hwnd,
                HMENU(id as isize as *mut _),
                hinst,
                None,
            )
        }
        .unwrap_or_default();
        if !btn.0.is_null() {
            unsafe {
                let _ = SendMessageW(btn, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
            }
        }
    }

    unsafe {
        let _ = SetForegroundWindow(hwnd);
    }

    let mut m = MSG::default();
    while unsafe { GetMessageW(&mut m, HWND::default(), 0, 0) }.0 > 0 {
        unsafe {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    unsafe {
        let _ = DeleteObject(font);
    }

    match DIFF_CHOICE.load(Ordering::Relaxed) {
        1 => DiffDecision::ApplyPlainText,
        2 => DiffDecision::CopyOnly,
        _ => DiffDecision::Cancel,
    }
}
