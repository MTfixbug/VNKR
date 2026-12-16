#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Pure Win32 single-file installer UI for VNKR v1.7.0.

use std::sync::atomic::{AtomicI32, AtomicIsize, AtomicU8, Ordering};

use viet_setup::ops::{
    detect_conflicting_imes, install, install_dir, is_installed, parse_args, to_wide_nul,
    uninstall, SetupMode,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, InvalidateRect, RoundRect, SelectObject, SetBkColor, SetBkMode, SetTextColor,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DEFAULT_QUALITY, DT_CENTER, DT_SINGLELINE,
    DT_VCENTER, FF_DONTCARE, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC, HFONT, HPEN, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::{
    GetModuleHandleW, SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows::Win32::UI::Controls::{
    BST_CHECKED, BST_UNCHECKED, DRAWITEMSTRUCT, ODS_DISABLED, ODS_SELECTED, WM_MOUSELEAVE,
};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW,
    GetDlgItem, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GetWindowTextLengthW,
    GetWindowTextW, IsDialogMessageW, KillTimer, LoadIconW, LoadImageW, MessageBoxW,
    PostQuitMessage, RegisterClassW, SendMessageW, SetLayeredWindowAttributes, SetTimer,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage, BM_GETCHECK,
    BM_SETCHECK, BS_AUTOCHECKBOX, BS_OWNERDRAW, GWLP_WNDPROC, HICON, HMENU, IDI_APPLICATION, IDYES,
    IMAGE_ICON, LR_DEFAULTCOLOR, LWA_ALPHA, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION,
    MB_OK, MB_YESNO, MSG, SM_CXSCREEN, SM_CYSCREEN, STM_SETIMAGE, SWP_NOMOVE, SWP_NOZORDER,
    SW_HIDE, SW_SHOW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CREATE,
    WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM, WM_MOUSEMOVE, WM_PAINT,
    WM_SETFONT, WM_TIMER, WNDCLASSW, WNDPROC, WS_CAPTION, WS_CHILD, WS_EX_LAYERED,
    WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

const SETUP_CLASS: &str = "VNKRSetupClassV16";
const SS_ICON_STYLE: u32 = 0x0000_0003;
const BS_MULTILINE_STYLE: u32 = 0x0000_2000;

const CLR_CANVAS: u32 = 0x00F9_F7F6;
const CLR_CARD: u32 = 0x00FF_FFFF;
const CLR_BORDER: u32 = 0x00EC_E6E2;
const CLR_TEXT: u32 = 0x002C_201A;
const CLR_MUTED: u32 = 0x0077_655A;
const CLR_WARN: u32 = 0x0012_479A; // warm amber/brown for conflict notice
const CLR_ACCENT: u32 = 0x0031_4BC8;
const CLR_ACCENT_HOVER: u32 = 0x0026_3EB2;
const CLR_ACCENT_PRESS: u32 = 0x001F_349B;
const CLR_SEC_BG: u32 = 0x00FF_FFFF;
const CLR_SEC_HOVER: u32 = 0x00F5_F1EE;
const CLR_SEC_PRESS: u32 = 0x00EC_E6E2;
const CLR_SEC_BORDER: u32 = 0x00E1_D5CB;

const ID_LOGO: i32 = 100;
const ID_TITLE: i32 = 101;
const ID_SUBTITLE: i32 = 102;
const ID_CARD_INFO: i32 = 103;
const ID_CHK_CONFLICT: i32 = 104;
const ID_STATUS: i32 = 105;
const ID_BTN_INSTALL: i32 = 201;
const ID_BTN_UNINSTALL: i32 = 202;
const ID_BTN_CLOSE: i32 = 203;
const TIMER_FADE: usize = 4101;

static UI_DPI: AtomicI32 = AtomicI32::new(96);
static FADE_ALPHA: AtomicU8 = AtomicU8::new(0);
static HOVERED_BTN: AtomicI32 = AtomicI32::new(0);
static LOGO_ICON: AtomicIsize = AtomicIsize::new(0);
static FONT_BODY: AtomicIsize = AtomicIsize::new(0);
static FONT_TITLE: AtomicIsize = AtomicIsize::new(0);
static FONT_SUB: AtomicIsize = AtomicIsize::new(0);
static BRUSH_CANVAS: AtomicIsize = AtomicIsize::new(0);
static BRUSH_CARD: AtomicIsize = AtomicIsize::new(0);
static PEN_BORDER: AtomicIsize = AtomicIsize::new(0);
static ORIG_BTN_PROC: AtomicIsize = AtomicIsize::new(0);

#[inline]
fn s(px: i32) -> i32 {
    let dpi = UI_DPI.load(Ordering::Relaxed).max(96);
    (px * dpi + 48) / 96
}

fn msgbox(parent: HWND, title: &str, text: &str, flags: u32) -> i32 {
    let t_w = to_wide_nul(title);
    let m_w = to_wide_nul(text);
    unsafe {
        MessageBoxW(
            parent,
            PCWSTR(m_w.as_ptr()),
            PCWSTR(t_w.as_ptr()),
            windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE(flags),
        )
        .0
    }
}

fn ctrl(hwnd: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(hwnd, id).unwrap_or_default() }
}

fn set_text(hwnd: HWND, id: i32, text: &str) {
    let c = ctrl(hwnd, id);
    if !c.0.is_null() {
        let w = to_wide_nul(text);
        unsafe {
            let _ = SetWindowTextW(c, PCWSTR(w.as_ptr()));
        }
    }
}

fn set_checked(hwnd: HWND, id: i32, checked: bool) {
    let c = ctrl(hwnd, id);
    if !c.0.is_null() {
        let state = if checked {
            BST_CHECKED.0 as usize
        } else {
            BST_UNCHECKED.0 as usize
        };
        unsafe {
            let _ = SendMessageW(c, BM_SETCHECK, WPARAM(state), LPARAM(0));
        }
    }
}

fn is_checked(hwnd: HWND, id: i32) -> bool {
    let c = ctrl(hwnd, id);
    if c.0.is_null() {
        return false;
    }
    let res = unsafe { SendMessageW(c, BM_GETCHECK, WPARAM(0), LPARAM(0)) };
    (res.0 as u32) == BST_CHECKED.0
}

unsafe extern "system" fn hover_btn_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            let id = windows::Win32::UI::WindowsAndMessaging::GetDlgCtrlID(hwnd);
            if HOVERED_BTN.swap(id, Ordering::Relaxed) != id {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                let _ = InvalidateRect(hwnd, None, false);
            }
        }
        WM_MOUSELEAVE => {
            HOVERED_BTN.store(0, Ordering::Relaxed);
            let _ = InvalidateRect(hwnd, None, false);
        }
        _ => {}
    }
    let orig = ORIG_BTN_PROC.load(Ordering::Relaxed);
    let orig_fn: WNDPROC = std::mem::transmute(orig);
    CallWindowProcW(orig_fn, hwnd, msg, wparam, lparam)
}

fn create_ctrl(
    ctx: (HWND, HINSTANCE, isize),
    class_name: &str,
    text: &str,
    style: u32,
    rect: [i32; 4],
    id: i32,
) -> HWND {
    let (parent, hinst, font) = ctx;
    let [x, y, w, h] = rect;
    let cls_w = to_wide_nul(class_name);
    let txt_w = to_wide_nul(text);
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(cls_w.as_ptr()),
            PCWSTR(txt_w.as_ptr()),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | style),
            s(x),
            s(y),
            s(w),
            s(h),
            parent,
            HMENU(id as isize as *mut _),
            hinst,
            None,
        )
        .unwrap_or_default()
    };
    if !hwnd.0.is_null() {
        if font != 0 {
            unsafe {
                let _ = SendMessageW(hwnd, WM_SETFONT, WPARAM(font as usize), LPARAM(1));
            }
        }
        if class_name == "BUTTON" && (style & (BS_OWNERDRAW as u32)) == (BS_OWNERDRAW as u32) {
            unsafe {
                let prev = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
                let _ = ORIG_BTN_PROC.compare_exchange(
                    0,
                    prev,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
                let _ = SetWindowLongPtrW(
                    hwnd,
                    GWLP_WNDPROC,
                    hover_btn_proc as *const () as usize as isize,
                );
            }
        }
    }
    hwnd
}

fn outer_size_for_client(w_px: i32, h_px: i32, dpi: u32) -> (i32, i32) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: w_px,
        bottom: h_px,
    };
    let style = WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut rc, style, false, WINDOW_EX_STYLE(0), dpi);
    }
    (rc.right - rc.left, rc.bottom - rc.top)
}

fn refresh_state_ui(hwnd: HWND) {
    let installed = is_installed();
    let dir = install_dir();
    let state_txt = if installed {
        "Đã cài đặt (có thể cập nhật đè hoặc gỡ sạch)"
    } else {
        "Chưa cài đặt — tự bật khởi động cùng Windows"
    };
    set_text(
        hwnd,
        ID_CARD_INFO,
        &format!("Thư mục: {}\nTrạng thái: {state_txt}", dir.display()),
    );
    set_text(
        hwnd,
        ID_BTN_INSTALL,
        if installed { "Cập nhật" } else { "Cài đặt" },
    );

    let conflicts = detect_conflicting_imes();
    let chk = ctrl(hwnd, ID_CHK_CONFLICT);
    if conflicts.is_empty() {
        if !chk.0.is_null() {
            unsafe {
                let _ = ShowWindow(chk, SW_HIDE);
            }
        }
    } else {
        set_text(
            hwnd,
            ID_CHK_CONFLICT,
            &format!("Tự tắt bộ gõ đang chạy ({}) để tránh xung đột", conflicts.join(", ")),
        );
        if !chk.0.is_null() {
            unsafe {
                let _ = ShowWindow(chk, SW_SHOW);
            }
        }
        set_checked(hwnd, ID_CHK_CONFLICT, true);
    }

    let uninst_btn = ctrl(hwnd, ID_BTN_UNINSTALL);
    if !uninst_btn.0.is_null() {
        unsafe {
            let _ = EnableWindow(uninst_btn, installed);
        }
    }
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
}

unsafe fn draw_owner_button(dis: &DRAWITEMSTRUCT) {
    let id = dis.CtlID as i32;
    let is_primary = id == ID_BTN_INSTALL;
    let hovered = HOVERED_BTN.load(Ordering::Relaxed) == id;
    let pressed = (dis.itemState.0 & ODS_SELECTED.0) != 0;
    let disabled = (dis.itemState.0 & ODS_DISABLED.0) != 0;

    let (bg_clr, border_clr, fg_clr) = if is_primary {
        let bg = if pressed {
            CLR_ACCENT_PRESS
        } else if hovered {
            CLR_ACCENT_HOVER
        } else {
            CLR_ACCENT
        };
        (bg, bg, 0x00FF_FFFF)
    } else {
        let bg = if pressed {
            CLR_SEC_PRESS
        } else if hovered && !disabled {
            CLR_SEC_HOVER
        } else {
            CLR_SEC_BG
        };
        let fg = if disabled { CLR_MUTED } else { CLR_TEXT };
        (bg, CLR_SEC_BORDER, fg)
    };

    let canvas_br = HBRUSH(BRUSH_CANVAS.load(Ordering::Relaxed) as *mut _);
    FillRect(dis.hDC, &dis.rcItem, canvas_br);

    let bg_br = CreateSolidBrush(COLORREF(bg_clr));
    let pen = CreatePen(PS_SOLID, 1, COLORREF(border_clr));
    let old_br = SelectObject(dis.hDC, bg_br);
    let old_pen = SelectObject(dis.hDC, pen);
    let _ = RoundRect(
        dis.hDC,
        dis.rcItem.left,
        dis.rcItem.top,
        dis.rcItem.right,
        dis.rcItem.bottom,
        s(8),
        s(8),
    );
    SelectObject(dis.hDC, old_pen);
    SelectObject(dis.hDC, old_br);
    let _ = DeleteObject(pen);
    let _ = DeleteObject(bg_br);

    let len = GetWindowTextLengthW(dis.hwndItem);
    if len > 0 {
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(dis.hwndItem, &mut buf) as usize;
        let mut rc = dis.rcItem;
        let body_font = HFONT(FONT_BODY.load(Ordering::Relaxed) as *mut _);
        let old_font = SelectObject(dis.hDC, body_font);
        SetBkMode(dis.hDC, TRANSPARENT);
        SetTextColor(dis.hDC, COLORREF(fg_clr));
        DrawTextW(
            dis.hDC,
            &mut buf[..copied],
            &mut rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(dis.hDC, old_font);
    }
}

unsafe extern "system" fn setup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            UI_DPI.store(dpi, Ordering::Relaxed);
            FADE_ALPHA.store(24, Ordering::Relaxed);
            HOVERED_BTN.store(0, Ordering::Relaxed);

            let br_canvas = CreateSolidBrush(COLORREF(CLR_CANVAS));
            let br_card = CreateSolidBrush(COLORREF(CLR_CARD));
            let pen_border = CreatePen(PS_SOLID, 1, COLORREF(CLR_BORDER));
            BRUSH_CANVAS.store(br_canvas.0 as isize, Ordering::Relaxed);
            BRUSH_CARD.store(br_card.0 as isize, Ordering::Relaxed);
            PEN_BORDER.store(pen_border.0 as isize, Ordering::Relaxed);

            let hinst = GetModuleHandleW(None)
                .map(|m| HINSTANCE(m.0))
                .unwrap_or_default();
            let face_w = to_wide_nul("Segoe UI");

            let hfont_body = CreateFontW(
                -s(13),
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                DEFAULT_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                PCWSTR(face_w.as_ptr()),
            );
            let hfont_title = CreateFontW(
                -s(19),
                0,
                0,
                0,
                FW_SEMIBOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                DEFAULT_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                PCWSTR(face_w.as_ptr()),
            );
            let hfont_sub = CreateFontW(
                -s(12),
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                DEFAULT_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                PCWSTR(face_w.as_ptr()),
            );
            FONT_BODY.store(hfont_body.0 as isize, Ordering::Relaxed);
            FONT_TITLE.store(hfont_title.0 as isize, Ordering::Relaxed);
            FONT_SUB.store(hfont_sub.0 as isize, Ordering::Relaxed);

            let body_ctx = (hwnd, hinst, hfont_body.0 as isize);
            let title_ctx = (hwnd, hinst, hfont_title.0 as isize);
            let sub_ctx = (hwnd, hinst, hfont_sub.0 as isize);

            let icon_box = create_ctrl((hwnd, hinst, 0), "STATIC", "", SS_ICON_STYLE, [22, 18, 44, 44], ID_LOGO);
            if let Ok(h_img) = LoadImageW(
                hinst,
                PCWSTR(std::ptr::without_provenance::<u16>(1)),
                IMAGE_ICON,
                s(44),
                s(44),
                LR_DEFAULTCOLOR,
            ) {
                LOGO_ICON.store(h_img.0 as isize, Ordering::Relaxed);
                let _ = SendMessageW(
                    icon_box,
                    STM_SETIMAGE,
                    WPARAM(IMAGE_ICON.0 as usize),
                    LPARAM(h_img.0 as isize),
                );
            }

            create_ctrl(title_ctx, "STATIC", "VNKR 1.7.0", 0, [76, 17, 220, 24], ID_TITLE);
            create_ctrl(
                sub_ctx,
                "STATIC",
                "Vietnam Keyboard Rust · make by Tấn Phúc",
                0,
                [76, 43, 372, 18],
                ID_SUBTITLE,
            );

            // Card info + conflict option
            create_ctrl(body_ctx, "STATIC", "", 0, [36, 86, 396, 40], ID_CARD_INFO);
            create_ctrl(
                body_ctx,
                "BUTTON",
                "",
                (BS_AUTOCHECKBOX as u32) | BS_MULTILINE_STYLE | WS_TABSTOP.0,
                [36, 130, 396, 34],
                ID_CHK_CONFLICT,
            );

            create_ctrl(
                sub_ctx,
                "STATIC",
                "Sẵn sàng cài đặt vào máy.",
                0,
                [22, 180, 424, 18],
                ID_STATUS,
            );

            create_ctrl(
                body_ctx,
                "BUTTON",
                "Cài đặt",
                (BS_OWNERDRAW as u32) | WS_TABSTOP.0,
                [162, 206, 96, 34],
                ID_BTN_INSTALL,
            );
            create_ctrl(
                body_ctx,
                "BUTTON",
                "Gỡ cài đặt",
                (BS_OWNERDRAW as u32) | WS_TABSTOP.0,
                [266, 206, 96, 34],
                ID_BTN_UNINSTALL,
            );
            create_ctrl(
                body_ctx,
                "BUTTON",
                "Đóng",
                (BS_OWNERDRAW as u32) | WS_TABSTOP.0,
                [370, 206, 78, 34],
                ID_BTN_CLOSE,
            );

            let (ow, oh) = outer_size_for_client(s(470), s(258), dpi as u32);
            let _ = SetWindowPos(hwnd, HWND::default(), 0, 0, ow, oh, SWP_NOMOVE | SWP_NOZORDER);

            refresh_state_ui(hwnd);
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 24, LWA_ALPHA);
            let _ = SetTimer(hwnd, TIMER_FADE, 16, None);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let canvas_br = HBRUSH(BRUSH_CANVAS.load(Ordering::Relaxed) as *mut _);
            FillRect(hdc, &ps.rcPaint, canvas_br);

            let card_br = HBRUSH(BRUSH_CARD.load(Ordering::Relaxed) as *mut _);
            let pen = HPEN(PEN_BORDER.load(Ordering::Relaxed) as *mut _);
            let old_br = SelectObject(hdc, card_br);
            let old_pen = SelectObject(hdc, pen);
            let _ = RoundRect(hdc, s(22), s(78), s(448), s(170), s(12), s(12));
            SelectObject(hdc, old_pen);
            SelectObject(hdc, old_br);

            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = HDC(wparam.0 as *mut _);
            let child = HWND(lparam.0 as *mut _);
            let cid = windows::Win32::UI::WindowsAndMessaging::GetDlgCtrlID(child);
            if cid == ID_CHK_CONFLICT {
                SetTextColor(hdc, COLORREF(CLR_WARN));
            } else if cid == ID_SUBTITLE || cid == ID_STATUS {
                SetTextColor(hdc, COLORREF(CLR_MUTED));
            } else {
                SetTextColor(hdc, COLORREF(CLR_TEXT));
            }

            if cid == ID_CARD_INFO || cid == ID_CHK_CONFLICT {
                SetBkColor(hdc, COLORREF(CLR_CARD));
                LRESULT(BRUSH_CARD.load(Ordering::Relaxed))
            } else {
                SetBkColor(hdc, COLORREF(CLR_CANVAS));
                LRESULT(BRUSH_CANVAS.load(Ordering::Relaxed))
            }
        }
        WM_DRAWITEM => {
            let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
            draw_owner_button(dis);
            LRESULT(1)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_FADE {
                let cur = FADE_ALPHA.load(Ordering::Relaxed);
                let next = cur.saturating_add(36);
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), next, LWA_ALPHA);
                if next == 255 {
                    FADE_ALPHA.store(255, Ordering::Relaxed);
                    let _ = KillTimer(hwnd, TIMER_FADE);
                } else {
                    FADE_ALPHA.store(next, Ordering::Relaxed);
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = (wparam.0 & 0xFFFF) as i32;
            match cmd {
                ID_BTN_INSTALL => {
                    set_text(hwnd, ID_STATUS, "Đang cài đặt và đăng ký TSF...");
                    let stop_conflicts = is_checked(hwnd, ID_CHK_CONFLICT);
                    match install(stop_conflicts, true) {
                        Ok(msg) => {
                            refresh_state_ui(hwnd);
                            set_text(hwnd, ID_STATUS, "Cài đặt hoàn tất.");
                            msgbox(hwnd, "VNKR 1.7.0", &msg, MB_OK.0 | MB_ICONINFORMATION.0);
                        }
                        Err(err) => {
                            set_text(hwnd, ID_STATUS, "Cài đặt thất bại.");
                            msgbox(hwnd, "Lỗi cài đặt VNKR", &err, MB_OK.0 | MB_ICONERROR.0);
                        }
                    }
                }
                ID_BTN_UNINSTALL => {
                    let ans = msgbox(
                        hwnd,
                        "Gỡ cài đặt VNKR",
                        "Bạn có chắc muốn gỡ VNKR khỏi máy?",
                        MB_YESNO.0 | MB_ICONQUESTION.0,
                    );
                    if ans == IDYES.0 {
                        set_text(hwnd, ID_STATUS, "Đang gỡ đăng ký TSF...");
                        match uninstall() {
                            Ok(msg) => {
                                refresh_state_ui(hwnd);
                                set_text(hwnd, ID_STATUS, "Đã gỡ cài đặt.");
                                msgbox(hwnd, "VNKR 1.7.0", &msg, MB_OK.0 | MB_ICONINFORMATION.0);
                            }
                            Err(err) => {
                                set_text(hwnd, ID_STATUS, "Gỡ cài đặt lỗi.");
                                msgbox(hwnd, "Lỗi gỡ VNKR", &err, MB_OK.0 | MB_ICONERROR.0);
                            }
                        }
                    }
                }
                ID_BTN_CLOSE | 2 => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, TIMER_FADE);
            let old_icon = LOGO_ICON.swap(0, Ordering::Relaxed);
            if old_icon != 0 {
                let _ = DestroyIcon(HICON(old_icon as *mut _));
            }
            for atom in [&FONT_BODY, &FONT_TITLE, &FONT_SUB, &BRUSH_CANVAS, &BRUSH_CARD, &PEN_BORDER]
            {
                let raw = atom.swap(0, Ordering::Relaxed);
                if raw != 0 {
                    let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(raw as *mut _));
                }
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn run_gui() -> i32 {
    let hinst = unsafe {
        GetModuleHandleW(None)
            .map(|m| HINSTANCE(m.0))
            .unwrap_or_default()
    };
    let hicon = unsafe {
        LoadIconW(hinst, PCWSTR(std::ptr::without_provenance::<u16>(1)))
            .or_else(|_| LoadIconW(HINSTANCE::default(), IDI_APPLICATION))
            .unwrap_or(HICON::default())
    };
    let class_w = to_wide_nul(SETUP_CLASS);
    let title_w = to_wide_nul("Cài đặt VNKR 1.7.0");

    let wc = WNDCLASSW {
        lpfnWndProc: Some(setup_wnd_proc),
        hInstance: hinst,
        hIcon: hicon,
        hbrBackground: HBRUSH::default(),
        lpszClassName: PCWSTR(class_w.as_ptr()),
        ..Default::default()
    };

    if unsafe { RegisterClassW(&wc) } == 0 {
        return 1;
    }

    let (win_w, win_h) = outer_size_for_client(470, 258, 96);
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let pos_x = ((screen_w - win_w) / 2).max(40);
    let pos_y = ((screen_h - win_h) / 2).max(40);

    let style = WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED,
            PCWSTR(class_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            style,
            pos_x,
            pos_y,
            win_w,
            win_h,
            HWND::default(),
            HMENU::default(),
            hinst,
            None,
        )
        .unwrap_or_default()
    };

    if hwnd.0.is_null() {
        return 1;
    }

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            if !IsDialogMessageW(hwnd, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    0
}

fn main() {
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
    let mode = parse_args(std::env::args().skip(1));
    let exit_code = match mode {
        SetupMode::InstallSilent => match install(true, true) {
            Ok(_) => 0,
            Err(err) => {
                msgbox(
                    HWND::default(),
                    "Lỗi cài đặt VNKR",
                    &err,
                    MB_OK.0 | MB_ICONERROR.0,
                );
                1
            }
        },
        SetupMode::Uninstall { silent } => {
            if !silent {
                let ans = msgbox(
                    HWND::default(),
                    "Gỡ cài đặt VNKR",
                    "Bạn có chắc muốn gỡ VNKR khỏi máy?",
                    MB_YESNO.0 | MB_ICONQUESTION.0,
                );
                if ans != IDYES.0 {
                    std::process::exit(0);
                }
            }
            match uninstall() {
                Ok(msg) => {
                    if !silent {
                        msgbox(
                            HWND::default(),
                            "VNKR 1.7.0",
                            &msg,
                            MB_OK.0 | MB_ICONINFORMATION.0,
                        );
                    }
                    0
                }
                Err(err) => {
                    if !silent {
                        msgbox(
                            HWND::default(),
                            "Lỗi gỡ VNKR",
                            &err,
                            MB_OK.0 | MB_ICONERROR.0,
                        );
                    }
                    1
                }
            }
        }
        SetupMode::Gui => run_gui(),
    };

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}
