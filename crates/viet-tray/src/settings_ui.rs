//! Pure Win32 Settings window for VNKR v1.8.0 (calm light theme, PerMonitorV2 DPI, native layout).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU8, Ordering};

use viet_config::{data_dir, AppConfig, ConfigLang, InputMethod, ProofreadHotkey, ToggleHotkey};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject, SetBkColor, SetBkMode,
    SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DT_CENTER, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC,
    HFONT, HPEN, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    BST_CHECKED, BST_UNCHECKED, DRAWITEMSTRUCT, ODS_DISABLED, ODS_SELECTED, WM_MOUSELEAVE,
};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, GetDlgItem,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, KillTimer,
    LoadImageW, RegisterClassW, SendMessageW, SetForegroundWindow, SetLayeredWindowAttributes,
    SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, BM_GETCHECK,
    BM_SETCHECK, BS_AUTOCHECKBOX, BS_OWNERDRAW, ES_AUTOVSCROLL, ES_MULTILINE, ES_WANTRETURN,
    GWLP_WNDPROC, HICON, HMENU, IMAGE_ICON, LR_DEFAULTCOLOR, LWA_ALPHA, SM_CXSCREEN, SM_CYSCREEN,
    STM_SETIMAGE, SWP_NOMOVE, SWP_NOZORDER, SW_HIDE, SW_SHOW, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM,
    WM_MOUSEMOVE, WM_PAINT, WM_SETFONT, WM_TIMER, WNDCLASSW, WNDPROC, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_EX_LAYERED, WS_MINIMIZEBOX, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::autostart::sync_auto_start;
use crate::format::{format_lang_map, format_macros, parse_lang_map, parse_macros};
use crate::signal_config_reload;

const SETTINGS_CLASS: &str = "VNKRSettingsClassV16";
const SS_ICON_STYLE: u32 = 0x0000_0003;

// Palette (Win32 COLORREF is 0x00BBGGRR)
const CLR_CANVAS: u32 = 0x00F9_F7F6; // #F6F7F9
const CLR_CARD: u32 = 0x00FF_FFFF; // #FFFFFF
const CLR_BORDER: u32 = 0x00EC_E6E2; // #E2E6EC
const CLR_DIVIDER: u32 = 0x00F5_F1EE; // #EEF1F5
const CLR_TEXT: u32 = 0x002C_201A; // #1A202C
const CLR_MUTED: u32 = 0x0077_655A; // #5A6577
const CLR_SECTION: u32 = 0x008B_7464; // #64748B
const CLR_ACCENT: u32 = 0x0031_4BC8; // #C84B31
const CLR_ACCENT_HOVER: u32 = 0x0026_3EB2; // #B23E26
const CLR_ACCENT_PRESS: u32 = 0x001F_349B; // #9B341F
const CLR_SEC_BG: u32 = 0x00FF_FFFF;
const CLR_SEC_HOVER: u32 = 0x00F5_F1EE; // #EEF1F5
const CLR_SEC_PRESS: u32 = 0x00EC_E6E2; // #E2E6EC
const CLR_SEC_BORDER: u32 = 0x00E1_D5CB; // #CBD5E1
const CLR_SEG_ACTIVE: u32 = 0x0048_372D; // #2D3748
const CLR_SEG_ACTIVE_PRESS: u32 = 0x0030_251E; // #1E2530
const CLR_SEG_TRACK: u32 = 0x00F9_F5F1; // #F1F5F9
const CLR_SEG_HOVER: u32 = 0x00F0_E8E2; // #E2E8F0
const CLR_SEG_TEXT: u32 = 0x0055_4133; // #334155

const LOGICAL_W: i32 = 540;
const CARD_W: i32 = 500;
const COMPACT_H: i32 = 364;
const EXPANDED_H: i32 = 820;
const FOOTER_COMPACT_Y: i32 = 314;

const ID_LOGO: i32 = 100;
const ID_TITLE: i32 = 101;
const ID_SUBTITLE: i32 = 102;
const ID_LBL_BASIC: i32 = 103;
const ID_CHK_ENABLED: i32 = 104;
const ID_CHK_AUTO_SWITCH: i32 = 105;
const ID_CHK_TYPO_REPAIR: i32 = 106;
const ID_CHK_MODERN_ORTHO: i32 = 107;
const ID_LBL_HOTKEY: i32 = 108;
const ID_SEG_CTRLSHIFT: i32 = 109;
const ID_SEG_ALTZ: i32 = 110;
const ID_SEG_ALTGRAVE: i32 = 111;
const ID_LBL_INPUT_METHOD: i32 = 112;
const ID_SEG_TELEX: i32 = 113;
const ID_SEG_VNI: i32 = 114;

// Advanced card controls (visible when expanded)
const ID_LBL_ADV: i32 = 120;
const ID_CHK_AUTO_START: i32 = 121;
const ID_CHK_W_TO_U_HORN: i32 = 122;
const ID_CHK_TEENCODE: i32 = 123;
const ID_CHK_SPELL_CHECK: i32 = 124;
const ID_CHK_RESTORE_INVALID: i32 = 125;
const ID_CHK_DIAG_LOG: i32 = 126;
const ID_CHK_SHOW_UNDERLINE: i32 = 127;
const ID_CHK_AUTO_UPDATE: i32 = 128;
const ID_CHK_SMART_PREDICT: i32 = 129;
const ID_LBL_DEFAULT_MODE: i32 = 130;
const ID_SEG_DEF_VI: i32 = 131;
const ID_SEG_DEF_EN: i32 = 132;
const ID_LBL_PROOFREAD: i32 = 133;
const ID_SEG_PR_CTRLALTV: i32 = 134;
const ID_SEG_PR_CTRLALTS: i32 = 135;
const ID_SEG_PR_ALTSHIFTV: i32 = 136;
const ID_SEG_PR_OFF: i32 = 137;
const ID_LBL_MACROS: i32 = 140;
const ID_EDIT_MACROS: i32 = 141;
const ID_LBL_PER_APP: i32 = 142;
const ID_LBL_PER_SITE: i32 = 143;
const ID_EDIT_PER_APP: i32 = 144;
const ID_EDIT_PER_SITE: i32 = 145;

const ID_BTN_TOGGLE_ADV: i32 = 201;
const ID_BTN_OPEN_DIR: i32 = 202;
const ID_BTN_SAVE: i32 = 203;
const ID_BTN_CLOSE: i32 = 204;

const TIMER_FADE: usize = 4001;
const TIMER_EXPAND: usize = 4002;

static SETTINGS_HWND: AtomicIsize = AtomicIsize::new(0);
static LOGO_ICON: AtomicIsize = AtomicIsize::new(0);
static FONT_BODY: AtomicIsize = AtomicIsize::new(0);
static FONT_TITLE: AtomicIsize = AtomicIsize::new(0);
static FONT_SUB: AtomicIsize = AtomicIsize::new(0);
static FONT_SECT: AtomicIsize = AtomicIsize::new(0);
static FONT_SEG_BOLD: AtomicIsize = AtomicIsize::new(0);
static BRUSH_CANVAS: AtomicIsize = AtomicIsize::new(0);
static BRUSH_CARD: AtomicIsize = AtomicIsize::new(0);
static PEN_BORDER: AtomicIsize = AtomicIsize::new(0);
static ORIG_BTN_PROC: AtomicIsize = AtomicIsize::new(0);

static UI_DPI: AtomicI32 = AtomicI32::new(96);
static FADE_ALPHA: AtomicU8 = AtomicU8::new(0);
static IS_EXPANDED: AtomicBool = AtomicBool::new(false);
static ANIM_STEP: AtomicI32 = AtomicI32::new(0);
static HOVERED_BTN: AtomicI32 = AtomicI32::new(0);
static SELECTED_HOTKEY: AtomicU8 = AtomicU8::new(0);
static SELECTED_INPUT_METHOD: AtomicU8 = AtomicU8::new(0);
static SELECTED_DEFAULT_MODE: AtomicU8 = AtomicU8::new(0);
static SELECTED_PROOFREAD_HK: AtomicU8 = AtomicU8::new(0);

#[inline]
fn s(px: i32) -> i32 {
    let dpi = UI_DPI.load(Ordering::Relaxed).max(96);
    (px * dpi + 48) / 96
}

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn get_ctrl(hwnd: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(hwnd, id).unwrap_or_default() }
}

fn set_check(hwnd: HWND, id: i32, checked: bool) {
    let c = get_ctrl(hwnd, id);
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
    let c = get_ctrl(hwnd, id);
    if c.0.is_null() {
        return false;
    }
    let res = unsafe { SendMessageW(c, BM_GETCHECK, WPARAM(0), LPARAM(0)) };
    (res.0 as u32) == BST_CHECKED.0
}

fn get_edit_text(hwnd: HWND, id: i32) -> String {
    let c = get_ctrl(hwnd, id);
    if c.0.is_null() {
        return String::new();
    }
    let len = unsafe { GetWindowTextLengthW(c) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len as usize) + 1];
    let copied = unsafe { GetWindowTextW(c, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..copied])
}

fn set_edit_text(hwnd: HWND, id: i32, text: &str) {
    let c = get_ctrl(hwnd, id);
    if !c.0.is_null() {
        let w = to_wide_nul(text);
        unsafe {
            let _ = SetWindowTextW(c, PCWSTR(w.as_ptr()));
        }
    }
}

fn set_ctrl_text(hwnd: HWND, id: i32, text: &str) {
    set_edit_text(hwnd, id, text);
}

fn set_ctrl_visible(hwnd: HWND, id: i32, visible: bool) {
    let c = get_ctrl(hwnd, id);
    if !c.0.is_null() {
        let cmd = if visible { SW_SHOW } else { SW_HIDE };
        unsafe {
            let _ = ShowWindow(c, cmd);
        }
    }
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
    ex_style: WINDOW_EX_STYLE,
    style: u32,
    rect: [i32; 4],
    id: i32,
) -> HWND {
    let (parent, hinst, font_raw) = ctx;
    let [x, y, w, h] = rect;
    let cls_w = to_wide_nul(class_name);
    let txt_w = to_wide_nul(text);
    let ctrl = unsafe {
        CreateWindowExW(
            ex_style,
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
    }
    .unwrap_or_default();

    if !ctrl.0.is_null() {
        if font_raw != 0 {
            unsafe {
                let _ = SendMessageW(ctrl, WM_SETFONT, WPARAM(font_raw as usize), LPARAM(1));
            }
        }
        if class_name == "BUTTON" && (style & (BS_OWNERDRAW as u32)) == (BS_OWNERDRAW as u32) {
            unsafe {
                let prev = GetWindowLongPtrW(ctrl, GWLP_WNDPROC);
                let _ = ORIG_BTN_PROC.compare_exchange(
                    0,
                    prev,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                );
                let _ = SetWindowLongPtrW(
                    ctrl,
                    GWLP_WNDPROC,
                    hover_btn_proc as *const () as usize as isize,
                );
            }
        }
    }
    ctrl
}

fn outer_size_for_client(w_px: i32, h_px: i32, dpi: u32) -> (i32, i32) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: w_px,
        bottom: h_px,
    };
    let style = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut rc, style, false, WINDOW_EX_STYLE(0), dpi);
    }
    (rc.right - rc.left, rc.bottom - rc.top)
}

fn apply_layout_height(hwnd: HWND, logical_h: i32, show_adv: bool) {
    let dpi = UI_DPI.load(Ordering::Relaxed).max(96) as u32;
    let footer_y = FOOTER_COMPACT_Y + (logical_h - COMPACT_H);

    for (id, x, w) in [
        (ID_BTN_TOGGLE_ADV, 20, 118),
        (ID_BTN_OPEN_DIR, 146, 152),
        (ID_BTN_SAVE, 356, 78),
        (ID_BTN_CLOSE, 442, 78),
    ] {
        let btn = get_ctrl(hwnd, id);
        if !btn.0.is_null() {
            unsafe {
                let _ = SetWindowPos(
                    btn,
                    HWND::default(),
                    s(x),
                    s(footer_y),
                    s(w),
                    s(34),
                    SWP_NOZORDER,
                );
            }
        }
    }

    for adv_id in ID_LBL_ADV..=ID_EDIT_PER_SITE {
        set_ctrl_visible(hwnd, adv_id, show_adv);
    }
    set_ctrl_visible(hwnd, ID_BTN_OPEN_DIR, show_adv);

    let (ow, oh) = outer_size_for_client(s(LOGICAL_W), s(logical_h), dpi);
    unsafe {
        let _ = SetWindowPos(hwnd, HWND::default(), 0, 0, ow, oh, SWP_NOMOVE | SWP_NOZORDER);
        let _ = InvalidateRect(hwnd, None, true);
    }
}

fn populate_controls(hwnd: HWND) {
    let cfg = AppConfig::load_or_create_default();
    set_check(hwnd, ID_CHK_ENABLED, cfg.enabled);
    set_check(hwnd, ID_CHK_AUTO_SWITCH, cfg.auto_switch);
    set_check(hwnd, ID_CHK_TYPO_REPAIR, cfg.typo_repair);
    set_check(hwnd, ID_CHK_MODERN_ORTHO, cfg.modern_orthography);
    set_check(hwnd, ID_CHK_AUTO_START, cfg.auto_start);
    set_check(hwnd, ID_CHK_W_TO_U_HORN, cfg.w_to_u_horn);
    set_check(hwnd, ID_CHK_TEENCODE, cfg.teencode);
    set_check(hwnd, ID_CHK_SPELL_CHECK, cfg.spell_check);
    set_check(hwnd, ID_CHK_RESTORE_INVALID, cfg.restore_on_invalid);
    set_check(hwnd, ID_CHK_DIAG_LOG, cfg.diagnostic_log);
    set_check(hwnd, ID_CHK_SHOW_UNDERLINE, cfg.show_underline);
    set_check(hwnd, ID_CHK_AUTO_UPDATE, cfg.auto_check_update);
    set_check(hwnd, ID_CHK_SMART_PREDICT, cfg.smart_predict);

    let idx = match cfg.toggle_hotkey {
        ToggleHotkey::CtrlShift => 0u8,
        ToggleHotkey::AltZ => 1u8,
        ToggleHotkey::AltGrave => 2u8,
    };
    SELECTED_HOTKEY.store(idx, Ordering::Relaxed);
    let method_idx = match cfg.input_method {
        InputMethod::Telex => 0u8,
        InputMethod::Vni => 1u8,
    };
    SELECTED_INPUT_METHOD.store(method_idx, Ordering::Relaxed);
    let def_idx = match cfg.default_mode {
        ConfigLang::Vi => 0u8,
        ConfigLang::En => 1u8,
    };
    SELECTED_DEFAULT_MODE.store(def_idx, Ordering::Relaxed);
    let pr_idx = match cfg.proofread_hotkey {
        ProofreadHotkey::CtrlAltV => 0u8,
        ProofreadHotkey::CtrlAltS => 1u8,
        ProofreadHotkey::AltShiftV => 2u8,
        ProofreadHotkey::Disabled => 3u8,
    };
    SELECTED_PROOFREAD_HK.store(pr_idx, Ordering::Relaxed);

    set_edit_text(hwnd, ID_EDIT_MACROS, &format_macros(&cfg.macros));
    set_edit_text(hwnd, ID_EDIT_PER_APP, &format_lang_map(&cfg.per_app));
    set_edit_text(hwnd, ID_EDIT_PER_SITE, &format_lang_map(&cfg.per_site));
}

fn save_from_controls(hwnd: HWND) {
    let mut cfg = AppConfig::load_or_create_default();
    cfg.enabled = is_checked(hwnd, ID_CHK_ENABLED);
    cfg.auto_switch = is_checked(hwnd, ID_CHK_AUTO_SWITCH);
    cfg.typo_repair = is_checked(hwnd, ID_CHK_TYPO_REPAIR);
    cfg.modern_orthography = is_checked(hwnd, ID_CHK_MODERN_ORTHO);
    cfg.auto_start = is_checked(hwnd, ID_CHK_AUTO_START);
    cfg.w_to_u_horn = is_checked(hwnd, ID_CHK_W_TO_U_HORN);
    cfg.teencode = is_checked(hwnd, ID_CHK_TEENCODE);
    cfg.spell_check = is_checked(hwnd, ID_CHK_SPELL_CHECK);
    cfg.restore_on_invalid = is_checked(hwnd, ID_CHK_RESTORE_INVALID);
    cfg.diagnostic_log = is_checked(hwnd, ID_CHK_DIAG_LOG);
    cfg.show_underline = is_checked(hwnd, ID_CHK_SHOW_UNDERLINE);
    cfg.auto_check_update = is_checked(hwnd, ID_CHK_AUTO_UPDATE);
    cfg.smart_predict = is_checked(hwnd, ID_CHK_SMART_PREDICT);

    cfg.toggle_hotkey = match SELECTED_HOTKEY.load(Ordering::Relaxed) {
        1 => ToggleHotkey::AltZ,
        2 => ToggleHotkey::AltGrave,
        _ => ToggleHotkey::CtrlShift,
    };
    cfg.input_method = match SELECTED_INPUT_METHOD.load(Ordering::Relaxed) {
        1 => InputMethod::Vni,
        _ => InputMethod::Telex,
    };
    cfg.default_mode = match SELECTED_DEFAULT_MODE.load(Ordering::Relaxed) {
        1 => ConfigLang::En,
        _ => ConfigLang::Vi,
    };
    cfg.proofread_hotkey = match SELECTED_PROOFREAD_HK.load(Ordering::Relaxed) {
        1 => ProofreadHotkey::CtrlAltS,
        2 => ProofreadHotkey::AltShiftV,
        3 => ProofreadHotkey::Disabled,
        _ => ProofreadHotkey::CtrlAltV,
    };

    cfg.macros = parse_macros(&get_edit_text(hwnd, ID_EDIT_MACROS));
    cfg.per_app = parse_lang_map(&get_edit_text(hwnd, ID_EDIT_PER_APP));
    cfg.per_site = parse_lang_map(&get_edit_text(hwnd, ID_EDIT_PER_SITE));

    let _ = cfg.save();
    sync_auto_start(cfg.auto_start);
    signal_config_reload();
}

pub fn open_data_folder(owner: HWND) {
    let dir: PathBuf = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let op_w = to_wide_nul("open");
    let dir_w = to_wide_nul(&dir.to_string_lossy());
    unsafe {
        ShellExecuteW(
            owner,
            PCWSTR(op_w.as_ptr()),
            PCWSTR(dir_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOW,
        );
    }
}

unsafe fn draw_card(hdc: HDC, x: i32, y: i32, w: i32, h: i32, radius: i32) {
    let card_br = HBRUSH(BRUSH_CARD.load(Ordering::Relaxed) as *mut _);
    let border_pen = HPEN(PEN_BORDER.load(Ordering::Relaxed) as *mut _);
    let old_br = SelectObject(hdc, card_br);
    let old_pen = SelectObject(hdc, border_pen);
    let _ = RoundRect(hdc, s(x), s(y), s(x + w), s(y + h), s(radius), s(radius));
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_br);
}

unsafe fn draw_segment_button(dis: &DRAWITEMSTRUCT, selected: bool) {
    let id = dis.CtlID as i32;
    let hovered = HOVERED_BTN.load(Ordering::Relaxed) == id;
    let pressed = (dis.itemState.0 & ODS_SELECTED.0) != 0;

    let track_br = CreateSolidBrush(COLORREF(CLR_SEG_TRACK));
    FillRect(dis.hDC, &dis.rcItem, track_br);
    let _ = DeleteObject(track_br);

    let (bg_clr, fg_clr, draw_fill) = if selected {
        let bg = if pressed {
            CLR_SEG_ACTIVE_PRESS
        } else {
            CLR_SEG_ACTIVE
        };
        (bg, 0x00FF_FFFF, true)
    } else if hovered {
        (CLR_SEG_HOVER, CLR_TEXT, true)
    } else {
        (CLR_SEG_TRACK, CLR_SEG_TEXT, false)
    };

    if draw_fill {
        let bg_br = CreateSolidBrush(COLORREF(bg_clr));
        let pen = CreatePen(PS_SOLID, 1, COLORREF(bg_clr));
        let old_br = SelectObject(dis.hDC, bg_br);
        let old_pen = SelectObject(dis.hDC, pen);
        let _ = RoundRect(
            dis.hDC,
            dis.rcItem.left,
            dis.rcItem.top,
            dis.rcItem.right,
            dis.rcItem.bottom,
            s(6),
            s(6),
        );
        SelectObject(dis.hDC, old_pen);
        SelectObject(dis.hDC, old_br);
        let _ = DeleteObject(pen);
        let _ = DeleteObject(bg_br);
    }

    let len = GetWindowTextLengthW(dis.hwndItem);
    if len > 0 {
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = GetWindowTextW(dis.hwndItem, &mut buf) as usize;
        let mut rc = dis.rcItem;
        let font = if selected {
            HFONT(FONT_SEG_BOLD.load(Ordering::Relaxed) as *mut _)
        } else {
            HFONT(FONT_BODY.load(Ordering::Relaxed) as *mut _)
        };
        let old_font = SelectObject(dis.hDC, font);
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

unsafe fn draw_owner_button(dis: &DRAWITEMSTRUCT) {
    let id = dis.CtlID as i32;
    if id == ID_SEG_CTRLSHIFT {
        draw_segment_button(dis, SELECTED_HOTKEY.load(Ordering::Relaxed) == 0);
        return;
    }
    if id == ID_SEG_ALTZ {
        draw_segment_button(dis, SELECTED_HOTKEY.load(Ordering::Relaxed) == 1);
        return;
    }
    if id == ID_SEG_ALTGRAVE {
        draw_segment_button(dis, SELECTED_HOTKEY.load(Ordering::Relaxed) == 2);
        return;
    }
    if id == ID_SEG_TELEX {
        draw_segment_button(dis, SELECTED_INPUT_METHOD.load(Ordering::Relaxed) == 0);
        return;
    }
    if id == ID_SEG_VNI {
        draw_segment_button(dis, SELECTED_INPUT_METHOD.load(Ordering::Relaxed) == 1);
        return;
    }
    if id == ID_SEG_DEF_VI {
        draw_segment_button(dis, SELECTED_DEFAULT_MODE.load(Ordering::Relaxed) == 0);
        return;
    }
    if id == ID_SEG_DEF_EN {
        draw_segment_button(dis, SELECTED_DEFAULT_MODE.load(Ordering::Relaxed) == 1);
        return;
    }
    if id == ID_SEG_PR_CTRLALTV {
        draw_segment_button(dis, SELECTED_PROOFREAD_HK.load(Ordering::Relaxed) == 0);
        return;
    }
    if id == ID_SEG_PR_CTRLALTS {
        draw_segment_button(dis, SELECTED_PROOFREAD_HK.load(Ordering::Relaxed) == 1);
        return;
    }
    if id == ID_SEG_PR_ALTSHIFTV {
        draw_segment_button(dis, SELECTED_PROOFREAD_HK.load(Ordering::Relaxed) == 2);
        return;
    }
    if id == ID_SEG_PR_OFF {
        draw_segment_button(dis, SELECTED_PROOFREAD_HK.load(Ordering::Relaxed) == 3);
        return;
    }

    let is_primary = id == ID_BTN_SAVE;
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
        } else if hovered {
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

fn make_font(px: i32, weight: i32) -> HFONT {
    let face = to_wide_nul("Segoe UI");
    unsafe {
        CreateFontW(
            -s(px),
            0,
            0,
            0,
            weight,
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

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            UI_DPI.store(dpi, Ordering::Relaxed);
            IS_EXPANDED.store(false, Ordering::Relaxed);
            ANIM_STEP.store(0, Ordering::Relaxed);
            FADE_ALPHA.store(24, Ordering::Relaxed);
            HOVERED_BTN.store(0, Ordering::Relaxed);

            let br_canvas = CreateSolidBrush(COLORREF(CLR_CANVAS));
            let br_card = CreateSolidBrush(COLORREF(CLR_CARD));
            let pen_border = CreatePen(PS_SOLID, 1, COLORREF(CLR_BORDER));
            BRUSH_CANVAS.store(br_canvas.0 as isize, Ordering::Relaxed);
            BRUSH_CARD.store(br_card.0 as isize, Ordering::Relaxed);
            PEN_BORDER.store(pen_border.0 as isize, Ordering::Relaxed);

            let font_body = make_font(13, FW_NORMAL.0 as i32);
            let font_title = make_font(20, FW_SEMIBOLD.0 as i32);
            let font_sub = make_font(12, FW_NORMAL.0 as i32);
            let font_sect = make_font(11, FW_SEMIBOLD.0 as i32);
            let font_seg_bold = make_font(12, FW_SEMIBOLD.0 as i32);
            FONT_BODY.store(font_body.0 as isize, Ordering::Relaxed);
            FONT_TITLE.store(font_title.0 as isize, Ordering::Relaxed);
            FONT_SUB.store(font_sub.0 as isize, Ordering::Relaxed);
            FONT_SECT.store(font_sect.0 as isize, Ordering::Relaxed);
            FONT_SEG_BOLD.store(font_seg_bold.0 as isize, Ordering::Relaxed);

            let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            let ctx_body = (hwnd, hinst, font_body.0 as isize);
            let ctx_title = (hwnd, hinst, font_title.0 as isize);
            let ctx_sub = (hwnd, hinst, font_sub.0 as isize);
            let ctx_sect = (hwnd, hinst, font_sect.0 as isize);

            // Header: Embedded crab logo + VNKR + clean subtitle
            let logo_box = create_ctrl(
                (hwnd, hinst, 0),
                "STATIC",
                "",
                WINDOW_EX_STYLE(0),
                SS_ICON_STYLE,
                [20, 14, 42, 42],
                ID_LOGO,
            );
            if let Ok(h_img) = LoadImageW(
                hinst,
                PCWSTR(std::ptr::without_provenance::<u16>(1)),
                IMAGE_ICON,
                s(42),
                s(42),
                LR_DEFAULTCOLOR,
            ) {
                LOGO_ICON.store(h_img.0 as isize, Ordering::Relaxed);
                let _ = SendMessageW(
                    logo_box,
                    STM_SETIMAGE,
                    WPARAM(IMAGE_ICON.0 as usize),
                    LPARAM(h_img.0 as isize),
                );
            }
            create_ctrl(
                ctx_title,
                "STATIC",
                "VNKR",
                WINDOW_EX_STYLE(0),
                0,
                [72, 13, 120, 24],
                ID_TITLE,
            );
            create_ctrl(
                ctx_sub,
                "STATIC",
                &format!(
                    "Phiên bản {} · Vietnam Keyboard Rust · make by Tấn Phúc",
                    env!("CARGO_PKG_VERSION")
                ),
                WINDOW_EX_STYLE(0),
                0,
                [72, 39, 448, 18],
                ID_SUBTITLE,
            );

            // Basic Card (x=20..520, y=68..264)
            create_ctrl(
                ctx_sect,
                "STATIC",
                "CƠ BẢN",
                WINDOW_EX_STYLE(0),
                0,
                [36, 79, 200, 16],
                ID_LBL_BASIC,
            );
            for (id, text, y) in [
                (ID_CHK_ENABLED, "Bật bộ gõ tiếng Việt", 99),
                (
                    ID_CHK_AUTO_SWITCH,
                    "Bảo vệ từ tiếng Anh / Code và tự chuyển Anh / Việt",
                    124,
                ),
                (
                    ID_CHK_TYPO_REPAIR,
                    "Sửa lỗi gõ nhanh (trườgn → trường, viecj → việc)",
                    149,
                ),
                (ID_CHK_MODERN_ORTHO, "Đặt dấu kiểu mới (hoà, thuý)", 174),
            ] {
                create_ctrl(
                    ctx_body,
                    "BUTTON",
                    text,
                    WINDOW_EX_STYLE(0),
                    (BS_AUTOCHECKBOX as u32) | WS_TABSTOP.0,
                    [36, y, 468, 22],
                    id,
                );
            }

            create_ctrl(
                ctx_sect,
                "STATIC",
                "KIỂU GÕ",
                WINDOW_EX_STYLE(0),
                0,
                [36, 222, 136, 16],
                ID_LBL_INPUT_METHOD,
            );
            for (id, label, x) in [
                (ID_SEG_TELEX, "Telex", 180),
                (ID_SEG_VNI, "VNI", 342),
            ] {
                create_ctrl(
                    ctx_body,
                    "BUTTON",
                    label,
                    WINDOW_EX_STYLE(0),
                    (BS_OWNERDRAW as u32) | WS_TABSTOP.0,
                    [x, 216, 158, 26],
                    id,
                );
            }

            create_ctrl(
                ctx_sect,
                "STATIC",
                "PHÍM TẮT ANH / VIỆT",
                WINDOW_EX_STYLE(0),
                0,
                [36, 262, 136, 16],
                ID_LBL_HOTKEY,
            );
            for (id, label, x) in [
                (ID_SEG_CTRLSHIFT, "Ctrl + Shift", 180),
                (ID_SEG_ALTZ, "Alt + Z", 288),
                (ID_SEG_ALTGRAVE, "Alt + `", 396),
            ] {
                create_ctrl(
                    ctx_body,
                    "BUTTON",
                    label,
                    WINDOW_EX_STYLE(0),
                    (BS_OWNERDRAW as u32) | WS_TABSTOP.0,
                    [x, 256, 104, 26],
                    id,
                );
            }

            // Advanced Card (x=20..520, y=312..682)
            create_ctrl(
                ctx_sect,
                "STATIC",
                "TÙY CHỌN NÂNG CAO",
                WINDOW_EX_STYLE(0),
                0,
                [36, 323, 220, 16],
                ID_LBL_ADV,
            );
            for (id, text, col, y) in [
                (ID_CHK_AUTO_START, "Khởi động cùng Windows", 0, 343),
                (ID_CHK_W_TO_U_HORN, "Gõ w đứng đầu ra ư", 1, 343),
                (ID_CHK_TEENCODE, "Hỗ trợ Teencode (ziệc, zậy, đc)", 0, 369),
                (ID_CHK_SPELL_CHECK, "Kiểm tra chính tả tiếng Việt", 1, 369),
                (ID_CHK_RESTORE_INVALID, "Trả phím gốc nếu sai chính tả", 0, 395),
                (ID_CHK_DIAG_LOG, "Ghi log chẩn đoán (né mật khẩu)", 1, 395),
            ] {
                let x = if col == 0 { 36 } else { 276 };
                create_ctrl(
                    ctx_body,
                    "BUTTON",
                    text,
                    WINDOW_EX_STYLE(0),
                    (BS_AUTOCHECKBOX as u32) | WS_TABSTOP.0,
                    [x, y, 228, 22],
                    id,
                );
            }
            create_ctrl(
                ctx_body,
                "BUTTON",
                "Hiện gạch dưới khi đang gõ",
                WINDOW_EX_STYLE(0),
                (BS_AUTOCHECKBOX as u32) | WS_TABSTOP.0,
                [36, 421, 228, 22],
                ID_CHK_SHOW_UNDERLINE,
            );
            create_ctrl(
                ctx_body,
                "BUTTON",
                "Tự kiểm tra cập nhật mới",
                WINDOW_EX_STYLE(0),
                (BS_AUTOCHECKBOX as u32) | WS_TABSTOP.0,
                [276, 421, 228, 22],
                ID_CHK_AUTO_UPDATE,
            );
            create_ctrl(
                ctx_body,
                "BUTTON",
                "Đoán từ và sửa lỗi theo ngữ cảnh (Việt / Anh)",
                WINDOW_EX_STYLE(0),
                (BS_AUTOCHECKBOX as u32) | WS_TABSTOP.0,
                [36, 447, 468, 22],
                ID_CHK_SMART_PREDICT,
            );

            create_ctrl(
                ctx_sect,
                "STATIC",
                "MẶC ĐỊNH MỞ MỚI",
                WINDOW_EX_STYLE(0),
                0,
                [36, 483, 136, 16],
                ID_LBL_DEFAULT_MODE,
            );
            for (id, label, x) in [
                (ID_SEG_DEF_VI, "Tiếng Việt (V)", 180),
                (ID_SEG_DEF_EN, "English (E)", 342),
            ] {
                create_ctrl(
                    ctx_body,
                    "BUTTON",
                    label,
                    WINDOW_EX_STYLE(0),
                    (BS_OWNERDRAW as u32) | WS_TABSTOP.0,
                    [x, 477, 158, 26],
                    id,
                );
            }

            create_ctrl(
                ctx_sect,
                "STATIC",
                "SOÁT LỖI BÔI ĐEN",
                WINDOW_EX_STYLE(0),
                0,
                [36, 519, 136, 16],
                ID_LBL_PROOFREAD,
            );
            for (id, label, x, w) in [
                (ID_SEG_PR_CTRLALTV, "Ctrl+Alt+V", 180, 82),
                (ID_SEG_PR_CTRLALTS, "Ctrl+Alt+S", 266, 82),
                (ID_SEG_PR_ALTSHIFTV, "Alt+Shift+V", 352, 86),
                (ID_SEG_PR_OFF, "Tắt", 442, 58),
            ] {
                create_ctrl(
                    ctx_body,
                    "BUTTON",
                    label,
                    WINDOW_EX_STYLE(0),
                    (BS_OWNERDRAW as u32) | WS_TABSTOP.0,
                    [x, 513, w, 26],
                    id,
                );
            }

            create_ctrl(
                ctx_sect,
                "STATIC",
                "GÕ TẮT / MACRO (PHÍM = GIÁ TRỊ)",
                WINDOW_EX_STYLE(0),
                0,
                [36, 555, 468, 16],
                ID_LBL_MACROS,
            );
            create_ctrl(
                ctx_body,
                "EDIT",
                "",
                WINDOW_EX_STYLE(0),
                (ES_MULTILINE as u32)
                    | (ES_AUTOVSCROLL as u32)
                    | (ES_WANTRETURN as u32)
                    | WS_BORDER.0
                    | WS_VSCROLL.0
                    | WS_TABSTOP.0,
                [36, 574, 468, 66],
                ID_EDIT_MACROS,
            );

            create_ctrl(
                ctx_sect,
                "STATIC",
                "NHỚ THEO APP (code.exe = En)",
                WINDOW_EX_STYLE(0),
                0,
                [36, 650, 228, 16],
                ID_LBL_PER_APP,
            );
            create_ctrl(
                ctx_sect,
                "STATIC",
                "NHỚ THEO WEB (github.com = En)",
                WINDOW_EX_STYLE(0),
                0,
                [276, 650, 228, 16],
                ID_LBL_PER_SITE,
            );
            create_ctrl(
                ctx_body,
                "EDIT",
                "",
                WINDOW_EX_STYLE(0),
                (ES_MULTILINE as u32)
                    | (ES_AUTOVSCROLL as u32)
                    | (ES_WANTRETURN as u32)
                    | WS_BORDER.0
                    | WS_VSCROLL.0
                    | WS_TABSTOP.0,
                [36, 669, 228, 76],
                ID_EDIT_PER_APP,
            );
            create_ctrl(
                ctx_body,
                "EDIT",
                "",
                WINDOW_EX_STYLE(0),
                (ES_MULTILINE as u32)
                    | (ES_AUTOVSCROLL as u32)
                    | (ES_WANTRETURN as u32)
                    | WS_BORDER.0
                    | WS_VSCROLL.0
                    | WS_TABSTOP.0,
                [276, 669, 228, 76],
                ID_EDIT_PER_SITE,
            );

            // Footer owner-draw buttons
            create_ctrl(
                ctx_body,
                "BUTTON",
                "Nâng cao ▾",
                WINDOW_EX_STYLE(0),
                (BS_OWNERDRAW as u32) | WS_TABSTOP.0,
                [20, FOOTER_COMPACT_Y, 118, 34],
                ID_BTN_TOGGLE_ADV,
            );
            create_ctrl(
                ctx_body,
                "BUTTON",
                "Thư mục cấu hình",
                WINDOW_EX_STYLE(0),
                (BS_OWNERDRAW as u32) | WS_TABSTOP.0,
                [146, FOOTER_COMPACT_Y, 152, 34],
                ID_BTN_OPEN_DIR,
            );
            create_ctrl(
                ctx_body,
                "BUTTON",
                "Lưu",
                WINDOW_EX_STYLE(0),
                (BS_OWNERDRAW as u32) | WS_TABSTOP.0,
                [356, FOOTER_COMPACT_Y, 78, 34],
                ID_BTN_SAVE,
            );
            create_ctrl(
                ctx_body,
                "BUTTON",
                "Đóng",
                WINDOW_EX_STYLE(0),
                (BS_OWNERDRAW as u32) | WS_TABSTOP.0,
                [442, FOOTER_COMPACT_Y, 78, 34],
                ID_BTN_CLOSE,
            );

            populate_controls(hwnd);
            apply_layout_height(hwnd, COMPACT_H, false);

            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 24, LWA_ALPHA);
            let _ = SetTimer(hwnd, TIMER_FADE, 16, None);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let canvas_br = HBRUSH(BRUSH_CANVAS.load(Ordering::Relaxed) as *mut _);
            FillRect(hdc, &ps.rcPaint, canvas_br);

            // Basic Card
            draw_card(hdc, 20, 68, CARD_W, 232, 12);

            // Subtle divider line inside Basic Card
            let div_pen = CreatePen(PS_SOLID, 1, COLORREF(CLR_DIVIDER));
            let old_pen = SelectObject(hdc, div_pen);
            let _ = MoveToEx(hdc, s(36), s(204), None);
            let _ = LineTo(hdc, s(504), s(204));
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(div_pen);

            // Input method 2-segment track + Hotkey 3-segment track
            let track_br = CreateSolidBrush(COLORREF(CLR_SEG_TRACK));
            let track_pen = CreatePen(PS_SOLID, 1, COLORREF(CLR_SEG_TRACK));
            let old_br = SelectObject(hdc, track_br);
            let old_tpen = SelectObject(hdc, track_pen);
            let _ = RoundRect(hdc, s(176), s(213), s(504), s(245), s(8), s(8));
            let _ = RoundRect(hdc, s(176), s(253), s(504), s(285), s(8), s(8));
            SelectObject(hdc, old_tpen);
            SelectObject(hdc, old_br);
            let _ = DeleteObject(track_pen);
            let _ = DeleteObject(track_br);

            // Advanced Card when expanded or animating open
            if IS_EXPANDED.load(Ordering::Relaxed) || ANIM_STEP.load(Ordering::Relaxed) > 0 {
                draw_card(hdc, 20, 312, CARD_W, 446, 12);
                let track_br = CreateSolidBrush(COLORREF(CLR_SEG_TRACK));
                let track_pen = CreatePen(PS_SOLID, 1, COLORREF(CLR_SEG_TRACK));
                let old_br = SelectObject(hdc, track_br);
                let old_tpen = SelectObject(hdc, track_pen);
                let _ = RoundRect(hdc, s(176), s(474), s(504), s(506), s(8), s(8));
                let _ = RoundRect(hdc, s(176), s(510), s(504), s(542), s(8), s(8));
                SelectObject(hdc, old_tpen);
                SelectObject(hdc, old_br);
                let _ = DeleteObject(track_pen);
                let _ = DeleteObject(track_br);
            }

            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = HDC(wparam.0 as *mut _);
            let child = HWND(lparam.0 as *mut _);
            let cid = windows::Win32::UI::WindowsAndMessaging::GetDlgCtrlID(child);
            let on_card = (ID_LBL_BASIC..=ID_EDIT_PER_SITE).contains(&cid);
            let is_section = matches!(
                cid,
                ID_LBL_BASIC
                    | ID_LBL_INPUT_METHOD
                    | ID_LBL_HOTKEY
                    | ID_LBL_ADV
                    | ID_LBL_DEFAULT_MODE
                    | ID_LBL_PROOFREAD
                    | ID_LBL_MACROS
                    | ID_LBL_PER_APP
                    | ID_LBL_PER_SITE
            );
            if is_section {
                SetTextColor(hdc, COLORREF(CLR_SECTION));
            } else if cid == ID_SUBTITLE {
                SetTextColor(hdc, COLORREF(CLR_MUTED));
            } else {
                SetTextColor(hdc, COLORREF(CLR_TEXT));
            }
            if on_card {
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
            let tid = wparam.0;
            if tid == TIMER_FADE {
                let cur = FADE_ALPHA.load(Ordering::Relaxed);
                let next = cur.saturating_add(36);
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), next, LWA_ALPHA);
                if next == 255 {
                    FADE_ALPHA.store(255, Ordering::Relaxed);
                    let _ = KillTimer(hwnd, TIMER_FADE);
                } else {
                    FADE_ALPHA.store(next, Ordering::Relaxed);
                }
            } else if tid == TIMER_EXPAND {
                let expanded = IS_EXPANDED.load(Ordering::Relaxed);
                let step = ANIM_STEP.fetch_add(1, Ordering::Relaxed) + 1;
                const TOTAL_STEPS: i32 = 10;
                if step >= TOTAL_STEPS {
                    let _ = KillTimer(hwnd, TIMER_EXPAND);
                    ANIM_STEP.store(0, Ordering::Relaxed);
                    let target_h = if expanded { EXPANDED_H } else { COMPACT_H };
                    apply_layout_height(hwnd, target_h, expanded);
                } else {
                    let t = (step as f32) / (TOTAL_STEPS as f32);
                    let ease = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
                    let (start_h, end_h) = if expanded {
                        (COMPACT_H as f32, EXPANDED_H as f32)
                    } else {
                        (EXPANDED_H as f32, COMPACT_H as f32)
                    };
                    let cur_h = (start_h + (end_h - start_h) * ease).round() as i32;
                    apply_layout_height(hwnd, cur_h, cur_h > COMPACT_H + 80);
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            match id {
                ID_SEG_TELEX | ID_SEG_VNI => {
                    let next_idx = if id == ID_SEG_VNI { 1u8 } else { 0u8 };
                    SELECTED_INPUT_METHOD.store(next_idx, Ordering::Relaxed);
                    for seg_id in [ID_SEG_TELEX, ID_SEG_VNI] {
                        let c = get_ctrl(hwnd, seg_id);
                        if !c.0.is_null() {
                            let _ = InvalidateRect(c, None, false);
                        }
                    }
                }
                ID_SEG_CTRLSHIFT | ID_SEG_ALTZ | ID_SEG_ALTGRAVE => {
                    let next_idx = match id {
                        ID_SEG_ALTZ => 1u8,
                        ID_SEG_ALTGRAVE => 2u8,
                        _ => 0u8,
                    };
                    SELECTED_HOTKEY.store(next_idx, Ordering::Relaxed);
                    for seg_id in [ID_SEG_CTRLSHIFT, ID_SEG_ALTZ, ID_SEG_ALTGRAVE] {
                        let c = get_ctrl(hwnd, seg_id);
                        if !c.0.is_null() {
                            let _ = InvalidateRect(c, None, false);
                        }
                    }
                }
                ID_SEG_DEF_VI | ID_SEG_DEF_EN => {
                    let next_idx = if id == ID_SEG_DEF_EN { 1u8 } else { 0u8 };
                    SELECTED_DEFAULT_MODE.store(next_idx, Ordering::Relaxed);
                    for seg_id in [ID_SEG_DEF_VI, ID_SEG_DEF_EN] {
                        let c = get_ctrl(hwnd, seg_id);
                        if !c.0.is_null() {
                            let _ = InvalidateRect(c, None, false);
                        }
                    }
                }
                ID_SEG_PR_CTRLALTV | ID_SEG_PR_CTRLALTS | ID_SEG_PR_ALTSHIFTV | ID_SEG_PR_OFF => {
                    let next_idx = match id {
                        ID_SEG_PR_CTRLALTS => 1u8,
                        ID_SEG_PR_ALTSHIFTV => 2u8,
                        ID_SEG_PR_OFF => 3u8,
                        _ => 0u8,
                    };
                    SELECTED_PROOFREAD_HK.store(next_idx, Ordering::Relaxed);
                    for seg_id in [
                        ID_SEG_PR_CTRLALTV,
                        ID_SEG_PR_CTRLALTS,
                        ID_SEG_PR_ALTSHIFTV,
                        ID_SEG_PR_OFF,
                    ] {
                        let c = get_ctrl(hwnd, seg_id);
                        if !c.0.is_null() {
                            let _ = InvalidateRect(c, None, false);
                        }
                    }
                }
                ID_BTN_TOGGLE_ADV => {
                    let next = !IS_EXPANDED.load(Ordering::Relaxed);
                    IS_EXPANDED.store(next, Ordering::Relaxed);
                    set_ctrl_text(
                        hwnd,
                        ID_BTN_TOGGLE_ADV,
                        if next { "Thu gọn ▴" } else { "Nâng cao ▾" },
                    );
                    ANIM_STEP.store(0, Ordering::Relaxed);
                    let _ = SetTimer(hwnd, TIMER_EXPAND, 16, None);
                }
                ID_BTN_SAVE => {
                    save_from_controls(hwnd);
                    let _ = DestroyWindow(hwnd);
                }
                ID_BTN_OPEN_DIR => open_data_folder(hwnd),
                ID_BTN_CLOSE | 2 => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, TIMER_FADE);
            let _ = KillTimer(hwnd, TIMER_EXPAND);
            SETTINGS_HWND.store(0, Ordering::Relaxed);
            let old_icon = LOGO_ICON.swap(0, Ordering::Relaxed);
            if old_icon != 0 {
                let _ = DestroyIcon(HICON(old_icon as *mut _));
            }
            for atom in [
                &FONT_BODY,
                &FONT_TITLE,
                &FONT_SUB,
                &FONT_SECT,
                &FONT_SEG_BOLD,
                &BRUSH_CANVAS,
                &BRUSH_CARD,
                &PEN_BORDER,
            ] {
                let raw = atom.swap(0, Ordering::Relaxed);
                if raw != 0 {
                    let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(raw as *mut _));
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn settings_hwnd() -> HWND {
    HWND(SETTINGS_HWND.load(Ordering::Relaxed) as *mut _)
}

pub fn show_settings_window(icon: HICON) {
    let existing = SETTINGS_HWND.load(Ordering::Relaxed);
    if existing != 0 {
        let hwnd = HWND(existing as *mut _);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        return;
    }

    let hinst: HINSTANCE = unsafe { GetModuleHandleW(None) }.unwrap_or_default().into();
    let cls_w = to_wide_nul(SETTINGS_CLASS);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(settings_wnd_proc),
        hInstance: hinst,
        hIcon: icon,
        hbrBackground: HBRUSH::default(),
        lpszClassName: PCWSTR(cls_w.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let (init_w, init_h) = outer_size_for_client(LOGICAL_W, COMPACT_H, 96);
    let x = ((screen_w - init_w) / 2).max(40);
    let y = ((screen_h - EXPANDED_H) / 2).max(40);

    let title_w = to_wide_nul(&format!("VNKR {} — Cài đặt", env!("CARGO_PKG_VERSION")));
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED,
            PCWSTR(cls_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_VISIBLE.0),
            x,
            y,
            init_w,
            init_h,
            HWND::default(),
            HMENU::default(),
            hinst,
            None,
        )
    }
    .unwrap_or_default();

    if !hwnd.0.is_null() {
        SETTINGS_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}
