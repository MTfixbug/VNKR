//! `VietTextService` COM server implementing TSF text input interfaces.
//!
//! Safety invariants:
//! 1. Every COM method body is wrapped in `catch_unwind` (never unwinds across FFI).
//! 2. `RefCell` borrows are strictly scoped and dropped BEFORE invoking any COM method.

use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Instant;

use viet_config::{
    config_path, debug_log_path, learned_whitelist_path, AppConfig, ConfigLang, ConfigWatcher,
    DiagnosticLogger, InputMethod as ConfigInputMethod, LearnedWhitelist, LearnedWhitelistWatcher,
    ProofreadHotkey, ToggleHotkey,
};
use viet_engine::phonology::has_vietnamese_diacritic;
use viet_engine::proofread::{proofread_text, ProofreadOptions};
use viet_engine::{EngineConfig, InputMethod, KeyAction, LangMode, TelexEngine};
use windows::core::{implement, Error, IUnknown, Interface, Result, GUID, PCWSTR};
use windows::Win32::Foundation::{BOOL, E_INVALIDARG, FALSE, LPARAM, TRUE, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyboardLayout, GetKeyboardState, GetKeyState, LoadKeyboardLayoutW, SendInput,
    ToUnicodeEx, HKL, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KLF_NOTELLSHELL, VIRTUAL_KEY, VK_BACK, VK_CONTROL,
    VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT,
    VK_LWIN, VK_MENU, VK_NEXT, VK_OEM_3, VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU,
    VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_KEYDOWN};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, IEnumTfDisplayAttributeInfo, ITfCategoryMgr, ITfComposition,
    ITfCompositionSink, ITfCompositionSink_Impl, ITfContext, ITfDisplayAttributeInfo,
    ITfDisplayAttributeProvider, ITfDisplayAttributeProvider_Impl, ITfDocumentMgr, ITfEditSession,
    ITfKeyEventSink, ITfKeyEventSink_Impl, ITfKeystrokeMgr, ITfLangBarItem, ITfLangBarItemMgr,
    ITfSource, ITfTextInputProcessor, ITfTextInputProcessorEx, ITfTextInputProcessorEx_Impl,
    ITfTextInputProcessor_Impl, ITfThreadMgr, ITfThreadMgrEventSink, ITfThreadMgrEventSink_Impl,
    TF_ES_ASYNCDONTCARE, TF_ES_READ, TF_ES_READWRITE, TF_ES_SYNC, TF_INVALID_COOKIE,
    TF_MOD_ALT, TF_MOD_CONTROL, TF_MOD_SHIFT, TF_PRESERVEDKEY,
};

use crate::context::{
    current_process_exe, extract_domain_from_title, foreground_hwnd_raw, foreground_window_title,
    is_password_or_disabled_context, notify_tray_mode, notify_tray_proofread_toast,
    notify_tray_run_proofread, poll_config_reload,
};
use crate::display_attr::{VnkrDisplayAttributeInfo, VnkrEnumDisplayAttributeInfo};
use crate::edit::{
    CommitCompositionSession, EndCompositionSession, GetSelectedTextSession,
    HasNonEmptySelectionSession, PeekContextBeforeCaretSession, PeekWordBeforeCaretSession,
    RecomposeBeforeCaretSession, ReplaceSelectedTextSession, UndoLastSession,
    UpdateCompositionSession,
};
use crate::guids::{
    GUID_DISPLAY_ATTR_VNKR, GUID_PRESERVEDKEY_ALT_GRAVE, GUID_PRESERVEDKEY_ALT_Z,
    GUID_PRESERVEDKEY_PROOFREAD,
};
use crate::langbar::{LangBarHandle, VnkrLangBarButton};
use crate::{dec_dll_ref, inc_dll_ref, DllRefGuard};

/// Tracks `Ctrl+Shift`, `Alt+Z`, and `Alt+\`` toggle hotkeys without hijacking shortcuts like `Ctrl+Shift+C`.
#[derive(Debug, Default)]
pub struct HotkeyTracker {
    ctrl_down: bool,
    shift_down: bool,
    ctrl_shift_armed: bool,
    ctrl_shift_dirtied: bool,
}

impl HotkeyTracker {
    pub fn on_key_down(
        &mut self,
        hotkey: ToggleHotkey,
        vk: u16,
        alt_down: bool,
        ctrl_down: bool,
        win_down: bool,
    ) -> bool {
        if vk == VK_CONTROL.0 || vk == VK_LCONTROL.0 || vk == VK_RCONTROL.0 {
            self.ctrl_down = true;
            if alt_down || win_down {
                self.ctrl_shift_dirtied = true;
                self.ctrl_shift_armed = false;
            } else if self.shift_down && !self.ctrl_shift_dirtied {
                self.ctrl_shift_armed = true;
            }
            return false;
        }
        if vk == VK_SHIFT.0 || vk == VK_LSHIFT.0 || vk == VK_RSHIFT.0 {
            self.shift_down = true;
            if alt_down || win_down {
                self.ctrl_shift_dirtied = true;
                self.ctrl_shift_armed = false;
            } else if self.ctrl_down && !self.ctrl_shift_dirtied {
                self.ctrl_shift_armed = true;
            }
            return false;
        }

        // Any other key pressed while Ctrl or Shift is down cancels Ctrl+Shift release toggle.
        if self.ctrl_down || self.shift_down {
            self.ctrl_shift_dirtied = true;
            self.ctrl_shift_armed = false;
        }

        match hotkey {
            ToggleHotkey::AltZ => alt_down && !ctrl_down && !win_down && vk == ('Z' as u16),
            ToggleHotkey::AltGrave => alt_down && !ctrl_down && !win_down && vk == VK_OEM_3.0,
            ToggleHotkey::CtrlShift => false,
        }
    }

    pub fn should_handle_key_up(&self, hotkey: ToggleHotkey, vk: u16) -> bool {
        if hotkey != ToggleHotkey::CtrlShift {
            return false;
        }
        let is_ctrl = vk == VK_CONTROL.0 || vk == VK_LCONTROL.0 || vk == VK_RCONTROL.0;
        let is_shift = vk == VK_SHIFT.0 || vk == VK_LSHIFT.0 || vk == VK_RSHIFT.0;
        (is_ctrl || is_shift)
            && (self.ctrl_down || self.shift_down || self.ctrl_shift_armed || self.ctrl_shift_dirtied)
    }

    pub fn on_key_up(&mut self, hotkey: ToggleHotkey, vk: u16) -> bool {
        let is_ctrl = vk == VK_CONTROL.0 || vk == VK_LCONTROL.0 || vk == VK_RCONTROL.0;
        let is_shift = vk == VK_SHIFT.0 || vk == VK_LSHIFT.0 || vk == VK_RSHIFT.0;
        if !is_ctrl && !is_shift {
            return false;
        }

        let should_toggle = hotkey == ToggleHotkey::CtrlShift
            && self.ctrl_shift_armed
            && !self.ctrl_shift_dirtied;

        if should_toggle {
            // Consume the chord once on the first key release so releasing the second key doesn't double-toggle.
            self.ctrl_shift_armed = false;
        }

        if is_ctrl {
            self.ctrl_down = false;
        }
        if is_shift {
            self.shift_down = false;
        }
        if !self.ctrl_down && !self.shift_down {
            self.ctrl_shift_armed = false;
            self.ctrl_shift_dirtied = false;
        }
        should_toggle
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

struct ServiceState {
    thread_mgr: Option<ITfThreadMgr>,
    client_id: u32,
    thread_sink_cookie: u32,
    display_attr_atom: u32,
    langbar_item: Option<ITfLangBarItem>,
    langbar_handle: Rc<LangBarHandle>,
    app_config: AppConfig,
    config_watcher: ConfigWatcher,
    whitelist_watcher: LearnedWhitelistWatcher,
    logger: DiagnosticLogger,
    engine: TelexEngine,
    hotkey: HotkeyTracker,
    exe_name: String,
    start_instant: Instant,
    last_reload_ms: u64,
    last_site_host: Option<String>,
    last_window_title: Option<String>,
    last_focus_hwnd: isize,
    suppress_recompose: bool,
    preserved_hotkey: Option<ToggleHotkey>,
    preserved_proofread_hotkey: Option<ProofreadHotkey>,
    last_alt_toggle_ms: u64,
    /// Fallback line ring-buffer (up to 16 recent words on the current line) for Terminal/Electron.
    line_ring_buffer: Vec<String>,
    /// Double-Esc / 3x-restore tracking for zero-cloud adaptive whitelist learning.
    last_escaped_word: Option<String>,
    last_escape_ms: u64,
    restore_counts: HashMap<String, u8>,
}

impl ServiceState {
    fn new() -> Self {
        let app_config = AppConfig::load_from(&config_path());
        let engine_cfg = to_engine_config(&app_config);
        let exe_name = current_process_exe();
        let mut engine = TelexEngine::new(engine_cfg);
        let wl = LearnedWhitelist::load_from(&learned_whitelist_path());
        engine.set_learned_whitelist(wl.words);
        let initial_mode = app_config
            .resolve_mode_with_title(&exe_name, None, None)
            .unwrap_or(app_config.default_mode);
        engine.set_mode(to_lang_mode(initial_mode));
        let initial_vi = engine.mode() == LangMode::Vi;
        let logger = DiagnosticLogger::new(debug_log_path(), app_config.diagnostic_log);
        Self {
            thread_mgr: None,
            client_id: 0,
            thread_sink_cookie: TF_INVALID_COOKIE,
            display_attr_atom: 0,
            langbar_item: None,
            langbar_handle: LangBarHandle::new(initial_vi),
            config_watcher: ConfigWatcher::new(config_path()),
            whitelist_watcher: LearnedWhitelistWatcher::new(learned_whitelist_path()),
            app_config,
            logger,
            engine,
            hotkey: HotkeyTracker::default(),
            exe_name,
            start_instant: Instant::now(),
            last_reload_ms: 0,
            last_site_host: None,
            last_window_title: None,
            last_focus_hwnd: 0,
            suppress_recompose: false,
            preserved_hotkey: None,
            preserved_proofread_hotkey: None,
            last_alt_toggle_ms: 0,
            line_ring_buffer: Vec::with_capacity(16),
            last_escaped_word: None,
            last_escape_ms: 0,
            restore_counts: HashMap::new(),
        }
    }

    fn record_committed_text_to_ring(&mut self, committed: &str) {
        if committed.contains('\n') || committed.contains('\r') {
            self.line_ring_buffer.clear();
            return;
        }
        for tok in committed.split_whitespace() {
            let clean = tok.trim_matches(|c: char| !c.is_alphabetic());
            if !clean.is_empty() && clean.len() <= 48 {
                if self.line_ring_buffer.len() >= 16 {
                    self.line_ring_buffer.remove(0);
                }
                self.line_ring_buffer.push(clean.to_lowercase());
            }
        }
    }

    fn fallback_last_two_words(&self) -> (Option<String>, Option<String>) {
        let len = self.line_ring_buffer.len();
        match len {
            0 => (None, None),
            1 => (None, Some(self.line_ring_buffer[0].clone())),
            _ => (
                Some(self.line_ring_buffer[len - 2].clone()),
                Some(self.line_ring_buffer[len - 1].clone()),
            ),
        }
    }

    fn record_escape_and_maybe_learn(&mut self, raw_word: &str, is_pw: bool) {
        if is_pw {
            return;
        }
        let lower = raw_word.trim().to_ascii_lowercase();
        if lower.len() < 2 || lower.len() > 48 || !lower.bytes().all(|b| b.is_ascii_alphabetic()) {
            return;
        }
        let now_ms = self.now_ms();
        self.last_escaped_word = Some(lower.clone());
        self.last_escape_ms = now_ms;
        let count = self.restore_counts.entry(lower.clone()).or_insert(0);
        *count = count.saturating_add(1);
        if *count >= 3 {
            self.engine.add_learned_word(&lower);
            let _ = LearnedWhitelist::add_word_and_save(&learned_whitelist_path(), &lower);
            self.restore_counts.remove(&lower);
        }
    }

    fn check_double_escape_learn(&mut self, is_pw: bool) {
        if is_pw {
            return;
        }
        let now_ms = self.now_ms();
        if now_ms.saturating_sub(self.last_escape_ms) <= 800 {
            if let Some(word) = self.last_escaped_word.take() {
                self.engine.add_learned_word(&word);
                let _ = LearnedWhitelist::add_word_and_save(&learned_whitelist_path(), &word);
                self.restore_counts.remove(&word);
            }
        } else {
            self.last_escaped_word = None;
        }
    }

    fn now_ms(&self) -> u64 {
        self.start_instant.elapsed().as_millis() as u64
    }

    fn reload_config_if_needed(&mut self, force: bool) -> Option<LangMode> {
        let now = self.now_ms();
        if !force && now.saturating_sub(self.last_reload_ms) < 2_000 {
            return None;
        }
        self.last_reload_ms = now;
        let mut changed_mode = None;
        if let Some(new_cfg) = poll_config_reload(&mut self.config_watcher) {
            let prev_mode = self.engine.mode();
            let eng_cfg = to_engine_config(&new_cfg);
            self.logger.set_enabled(new_cfg.diagnostic_log);
            self.engine.set_config(eng_cfg);
            if let Some(lang) = new_cfg.resolve_mode_with_title(
                &self.exe_name,
                self.last_site_host.as_deref(),
                self.last_window_title.as_deref(),
            ) {
                self.engine.set_mode(to_lang_mode(lang));
            } else if new_cfg.default_mode != self.app_config.default_mode || force {
                self.engine.set_mode(to_lang_mode(new_cfg.default_mode));
            }
            self.app_config = new_cfg;
            let next_mode = self.engine.mode();
            if next_mode != prev_mode {
                changed_mode = Some(next_mode);
            }
        }
        if let Some(wl) = self.whitelist_watcher.reload_if_changed() {
            self.engine.set_learned_whitelist(wl.words);
        }
        changed_mode
    }

    fn apply_focus_context(&mut self) {
        let hwnd = foreground_hwnd_raw();
        let hwnd_changed = hwnd != 0 && hwnd != self.last_focus_hwnd;
        self.last_focus_hwnd = hwnd;

        let title = foreground_window_title();
        let is_browser = matches!(
            self.exe_name.as_str(),
            "chrome.exe" | "msedge.exe" | "firefox.exe" | "brave.exe" | "vivaldi.exe" | "opera.exe"
        );
        let site = if is_browser {
            title.as_deref().and_then(extract_domain_from_title)
        } else {
            None
        };
        self.last_site_host = site.clone();
        self.last_window_title = title.clone();

        if let Some(lang) = self.app_config.resolve_mode_with_title(
            &self.exe_name,
            site.as_deref(),
            title.as_deref(),
        ) {
            self.engine.set_mode(to_lang_mode(lang));
        } else if hwnd_changed {
            // New window without an explicit override always starts in factory default mode (`Vi`).
            self.engine.set_mode(to_lang_mode(self.app_config.default_mode));
        }
    }
}

fn to_engine_config(cfg: &AppConfig) -> EngineConfig {
    EngineConfig {
        enabled: cfg.enabled,
        input_method: match cfg.input_method {
            ConfigInputMethod::Telex => InputMethod::Telex,
            ConfigInputMethod::Vni => InputMethod::Vni,
        },
        modern_orthography: cfg.modern_orthography,
        spell_check: cfg.spell_check,
        restore_on_invalid: cfg.restore_on_invalid,
        auto_switch: cfg.auto_switch,
        typo_repair: cfg.typo_repair,
        teencode: cfg.teencode,
        w_to_u_horn: cfg.w_to_u_horn,
        smart_predict: cfg.smart_predict,
        pause_auto_secs: cfg.pause_auto_secs,
        macros: cfg.macros.clone(),
    }
}

fn preserved_spec(hotkey: ToggleHotkey) -> Option<(GUID, TF_PRESERVEDKEY)> {
    match hotkey {
        ToggleHotkey::AltZ => Some((
            GUID_PRESERVEDKEY_ALT_Z,
            TF_PRESERVEDKEY {
                uVKey: 'Z' as u32,
                uModifiers: TF_MOD_ALT,
            },
        )),
        ToggleHotkey::AltGrave => Some((
            GUID_PRESERVEDKEY_ALT_GRAVE,
            TF_PRESERVEDKEY {
                uVKey: VK_OEM_3.0 as u32,
                uModifiers: TF_MOD_ALT,
            },
        )),
        ToggleHotkey::CtrlShift => None,
    }
}

fn preserved_proofread_spec(hotkey: ProofreadHotkey) -> Option<(GUID, TF_PRESERVEDKEY)> {
    match hotkey {
        ProofreadHotkey::CtrlAltV => Some((
            GUID_PRESERVEDKEY_PROOFREAD,
            TF_PRESERVEDKEY {
                uVKey: 'V' as u32,
                uModifiers: TF_MOD_CONTROL | TF_MOD_ALT,
            },
        )),
        ProofreadHotkey::CtrlAltS => Some((
            GUID_PRESERVEDKEY_PROOFREAD,
            TF_PRESERVEDKEY {
                uVKey: 'S' as u32,
                uModifiers: TF_MOD_CONTROL | TF_MOD_ALT,
            },
        )),
        ProofreadHotkey::AltShiftV => Some((
            GUID_PRESERVEDKEY_PROOFREAD,
            TF_PRESERVEDKEY {
                uVKey: 'V' as u32,
                uModifiers: TF_MOD_ALT | TF_MOD_SHIFT,
            },
        )),
        ProofreadHotkey::Disabled => None,
    }
}

fn matches_proofread_key(
    hk: ProofreadHotkey,
    vk: u16,
    ctrl_down: bool,
    alt_down: bool,
    shift_down: bool,
    win_down: bool,
) -> bool {
    if win_down {
        return false;
    }
    match hk {
        ProofreadHotkey::CtrlAltV => ctrl_down && alt_down && !shift_down && vk == ('V' as u16),
        ProofreadHotkey::CtrlAltS => ctrl_down && alt_down && !shift_down && vk == ('S' as u16),
        ProofreadHotkey::AltShiftV => !ctrl_down && alt_down && shift_down && vk == ('V' as u16),
        ProofreadHotkey::Disabled => false,
    }
}

fn is_clipboard_fallback_app(exe_lower: &str) -> bool {
    matches!(
        exe_lower,
        "zalo.exe"
            | "teams.exe"
            | "ms-teams.exe"
            | "slack.exe"
            | "winword.exe"
            | "excel.exe"
            | "outlook.exe"
            | "olk.exe"
            | "chrome.exe"
            | "msedge.exe"
            | "firefox.exe"
            | "brave.exe"
            | "vivaldi.exe"
            | "opera.exe"
    )
}

fn to_lang_mode(lang: ConfigLang) -> LangMode {
    match lang {
        ConfigLang::Vi => LangMode::Vi,
        ConfigLang::En => LangMode::En,
    }
}

fn is_key_down_vk(vk: i32) -> bool {
    (unsafe { GetKeyState(vk) } as u16 & 0x8000) != 0
}

fn is_ctrl_vk(vk: u16) -> bool {
    vk == VK_CONTROL.0 || vk == VK_LCONTROL.0 || vk == VK_RCONTROL.0
}

fn is_alt_vk(vk: u16) -> bool {
    vk == VK_MENU.0 || vk == VK_LMENU.0 || vk == VK_RMENU.0
}

fn is_win_vk(vk: u16) -> bool {
    vk == VK_LWIN.0 || vk == VK_RWIN.0
}

fn is_shift_vk(vk: u16) -> bool {
    vk == VK_SHIFT.0 || vk == VK_LSHIFT.0 || vk == VK_RSHIFT.0
}

fn is_modifier_vk(vk: u16) -> bool {
    is_ctrl_vk(vk) || is_alt_vk(vk) || is_win_vk(vk) || is_shift_vk(vk)
}

fn should_eat_backspace(has_raw: bool, has_undo: bool, has_selection: bool) -> bool {
    !has_selection && (has_raw || has_undo)
}

fn is_navigation_or_commit_vk(vk: u16) -> bool {
    matches!(
        vk,
        x if x == VK_TAB.0
            || x == VK_LEFT.0
            || x == VK_RIGHT.0
            || x == VK_UP.0
            || x == VK_DOWN.0
            || x == VK_HOME.0
            || x == VK_END.0
            || x == VK_PRIOR.0
            || x == VK_NEXT.0
            || x == VK_DELETE.0
    )
}

fn should_eat_ctrl_shortcut(
    ctrl_down: bool,
    alt_down: bool,
    win_down: bool,
    vk: u16,
    has_raw: bool,
    has_comp: bool,
) -> bool {
    ctrl_down && !alt_down && !win_down && !is_modifier_vk(vk) && (has_raw || has_comp)
}

fn should_eat_navigation_or_enter(
    vk: u16,
    has_raw: bool,
    has_comp: bool,
    has_selection: bool,
) -> bool {
    !has_selection && (has_raw || has_comp) && (vk == VK_RETURN.0 || is_navigation_or_commit_vk(vk))
}

fn make_kbd_input(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0x564E_4B52,
            },
        },
    }
}

fn replay_key(vk: u16, lparam: LPARAM, ensure_ctrl: bool) {
    let scan_code = ((lparam.0 >> 16) & 0xFF) as u16;
    let ext = if (lparam.0 & 0x0100_0000) != 0 {
        KEYEVENTF_EXTENDEDKEY
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    let ctrl_already_down = is_key_down_vk(VK_CONTROL.0 as i32)
        || is_key_down_vk(VK_LCONTROL.0 as i32)
        || is_key_down_vk(VK_RCONTROL.0 as i32);
    let wrap_ctrl = ensure_ctrl && !ctrl_already_down;

    let mut inputs = Vec::with_capacity(4);
    if wrap_ctrl {
        inputs.push(make_kbd_input(VK_CONTROL, 0x1D, KEYBD_EVENT_FLAGS(0)));
    }
    inputs.push(make_kbd_input(VIRTUAL_KEY(vk), scan_code, ext));
    inputs.push(make_kbd_input(
        VIRTUAL_KEY(vk),
        scan_code,
        ext | KEYEVENTF_KEYUP,
    ));
    if wrap_ctrl {
        inputs.push(make_kbd_input(VK_CONTROL, 0x1D, KEYEVENTF_KEYUP));
    }

    let sent = unsafe { SendInput(&inputs, core::mem::size_of::<INPUT>() as i32) };
    if sent == 0 {
        let hwnd = unsafe { GetFocus() };
        if !hwnd.0.is_null() {
            unsafe {
                let _ = PostMessageW(hwnd, WM_KEYDOWN, WPARAM(vk as usize), lparam);
            }
        }
    }
}

fn us_qwerty_hkl() -> HKL {
    static US_HKL: OnceLock<usize> = OnceLock::new();
    let raw = *US_HKL.get_or_init(|| {
        let klid: Vec<u16> = "00000409\0".encode_utf16().collect();
        match unsafe { LoadKeyboardLayoutW(PCWSTR(klid.as_ptr()), KLF_NOTELLSHELL) } {
            Ok(hkl) if !hkl.0.is_null() => hkl.0 as usize,
            _ => 0x0000_0409usize,
        }
    });
    HKL(raw as *mut core::ffi::c_void)
}

#[inline]
fn is_legacy_vi_layout_active() -> bool {
    ((unsafe { GetKeyboardLayout(0) }.0 as usize) & 0xFFFF) == 0x042A
}

fn translate_vk_to_char(vk: u16, lparam: LPARAM) -> Option<char> {
    let mut kbd = [0u8; 256];
    if unsafe { GetKeyboardState(&mut kbd) }.is_err() {
        return None;
    }
    let scan_code = ((lparam.0 >> 16) & 0xFF) as u32;
    let mut buf = [0u16; 8];
    // Translate using US QWERTY HKL + flag 0x4 (do not disturb active keyboard dead-key state).
    let count = unsafe { ToUnicodeEx(vk as u32, scan_code, &kbd, &mut buf, 0x4, us_qwerty_hkl()) };
    if count == 1 {
        char::from_u32(buf[0] as u32)
    } else {
        None
    }
}

#[implement(
    ITfTextInputProcessorEx,
    ITfTextInputProcessor,
    ITfKeyEventSink,
    ITfCompositionSink,
    ITfThreadMgrEventSink,
    ITfDisplayAttributeProvider
)]
pub struct VietTextService {
    state: RefCell<ServiceState>,
    comp_slot: Rc<RefCell<Option<ITfComposition>>>,
}

impl VietTextService {
    pub fn new() -> Self {
        inc_dll_ref();
        Self {
            state: RefCell::new(ServiceState::new()),
            comp_slot: Rc::new(RefCell::new(None)),
        }
    }

    fn comp_sink(&self) -> Result<ITfCompositionSink> {
        unsafe { self.cast::<ITfCompositionSink>() }
    }

    fn sync_preserved_key(&self, unregister_only: bool) {
        let (tm_opt, tid, prev_hk, target_hk, prev_pr, target_pr) = {
            let mut st = self.state.borrow_mut();
            let target = if unregister_only {
                None
            } else {
                Some(st.app_config.toggle_hotkey)
            };
            let target_pr = if unregister_only {
                None
            } else {
                Some(st.app_config.proofread_hotkey)
            };
            let prev = st.preserved_hotkey;
            let prev_pr = st.preserved_proofread_hotkey;
            if prev == target && prev_pr == target_pr {
                return;
            }
            st.preserved_hotkey = target;
            st.preserved_proofread_hotkey = target_pr;
            (st.thread_mgr.clone(), st.client_id, prev, target, prev_pr, target_pr)
        };

        let Some(tm) = tm_opt else {
            return;
        };
        let Ok(key_mgr) = tm.cast::<ITfKeystrokeMgr>() else {
            return;
        };

        if prev_hk != target_hk {
            if let Some(old_hk) = prev_hk {
                if let Some((guid, pk)) = preserved_spec(old_hk) {
                    unsafe {
                        let _ = key_mgr.UnpreserveKey(&guid, &pk);
                    }
                }
            }
            if let Some(new_hk) = target_hk {
                if let Some((guid, pk)) = preserved_spec(new_hk) {
                    let desc: Vec<u16> = "VNKR Toggle".encode_utf16().collect();
                    unsafe {
                        let _ = key_mgr.PreserveKey(tid, &guid, &pk, &desc);
                    }
                }
            }
        }
        if prev_pr != target_pr {
            if let Some(old_pr) = prev_pr {
                if let Some((guid, pk)) = preserved_proofread_spec(old_pr) {
                    unsafe {
                        let _ = key_mgr.UnpreserveKey(&guid, &pk);
                    }
                }
            }
            if let Some(new_pr) = target_pr {
                if let Some((guid, pk)) = preserved_proofread_spec(new_pr) {
                    let desc: Vec<u16> = "VNKR Proofread".encode_utf16().collect();
                    unsafe {
                        let _ = key_mgr.PreserveKey(tid, &guid, &pk, &desc);
                    }
                }
            }
        }
    }

    fn run_proofread_hybrid(&self, pic: Option<&ITfContext>) {
        if is_password_or_disabled_context(pic) {
            return;
        }
        let (exe_name, client_id, modern, teencode) = {
            let st = self.state.borrow();
            (
                st.exe_name.clone(),
                st.client_id,
                st.app_config.modern_orthography,
                st.app_config.teencode,
            )
        };
        self.commit_current_if_any(pic, client_id);

        if let Some(ctx) = pic {
            if !is_clipboard_fallback_app(&exe_name) {
                let sel_slot = Rc::new(RefCell::new(None));
                let read_sess: ITfEditSession = GetSelectedTextSession {
                    context: ctx.clone(),
                    result: Rc::clone(&sel_slot),
                    _dll_ref: DllRefGuard::new(),
                }
                .into();
                self.request_edit_read(ctx, client_id, read_sess);
                let selected_opt = { sel_slot.borrow_mut().take() };
                if let Some(selected) = selected_opt {
                    if !selected.trim().is_empty() {
                        let wl = LearnedWhitelist::load_from(&learned_whitelist_path());
                        let opts = ProofreadOptions {
                            modern_orthography: modern,
                            teencode,
                            learned_whitelist: wl.words,
                        };
                        let res = proofread_text(&selected, &opts);
                        if res.changes.is_empty() {
                            notify_tray_proofread_toast(0, true);
                            return;
                        }
                        let applied_slot = Rc::new(RefCell::new(false));
                        let rep_sess: ITfEditSession = ReplaceSelectedTextSession {
                            context: ctx.clone(),
                            replacement_utf16: res.output.encode_utf16().collect(),
                            applied: Rc::clone(&applied_slot),
                            _dll_ref: DllRefGuard::new(),
                        }
                        .into();
                        if self.request_edit_sync(ctx, client_id, &rep_sess)
                            && *applied_slot.borrow()
                        {
                            notify_tray_proofread_toast(res.changes.len(), false);
                            return;
                        }
                    }
                }
            }
        }

        // Clipboard fallback path handled safely on worker thread in `vnkr-tray.exe`.
        notify_tray_run_proofread();
    }

    fn sync_mode_ui(&self, mode: LangMode) {
        let handle = { Rc::clone(&self.state.borrow().langbar_handle) };
        handle.set_mode_vi(mode == LangMode::Vi);
        notify_tray_mode(mode);
    }

    fn request_edit_sync(&self, ctx: &ITfContext, client_id: u32, session: &ITfEditSession) -> bool {
        let res = unsafe { ctx.RequestEditSession(client_id, session, TF_ES_SYNC | TF_ES_READWRITE) };
        matches!(res, Ok(hr) if hr.is_ok())
    }

    fn request_edit(&self, ctx: &ITfContext, client_id: u32, session: ITfEditSession) {
        if !self.request_edit_sync(ctx, client_id, &session) {
            unsafe {
                let _ = ctx.RequestEditSession(
                    client_id,
                    &session,
                    TF_ES_ASYNCDONTCARE | TF_ES_READWRITE,
                );
            }
        }
    }

    fn request_edit_read(&self, ctx: &ITfContext, client_id: u32, session: ITfEditSession) {
        unsafe {
            let _ = ctx.RequestEditSession(client_id, &session, TF_ES_SYNC | TF_ES_READ);
        }
    }

    fn has_non_empty_selection(&self, pic: Option<&ITfContext>, client_id: u32) -> bool {
        let Some(ctx) = pic else {
            return false;
        };
        let flag = Rc::new(RefCell::new(false));
        let sess: ITfEditSession = HasNonEmptySelectionSession {
            context: ctx.clone(),
            has_selection: Rc::clone(&flag),
            _dll_ref: DllRefGuard::new(),
        }
        .into();
        self.request_edit_read(ctx, client_id, sess);
        let result = *flag.borrow();
        result
    }

    fn abandon_composition_preserving_selection(&self, pic: Option<&ITfContext>, client_id: u32) {
        self.state.borrow_mut().engine.reset();
        self.end_active_composition(pic, client_id);
    }

    fn end_active_composition(&self, ctx: Option<&ITfContext>, client_id: u32) {
        let has_comp = { self.comp_slot.borrow().is_some() };
        if !has_comp {
            return;
        }
        if let Some(c) = ctx {
            let sess: ITfEditSession = EndCompositionSession {
                comp_slot: Rc::clone(&self.comp_slot),
                _dll_ref: DllRefGuard::new(),
            }
            .into();
            self.request_edit(c, client_id, sess);
        } else {
            *self.comp_slot.borrow_mut() = None;
        }
    }

    fn commit_current_if_any(&self, ctx: Option<&ITfContext>, client_id: u32) {
        self.commit_current_with_mode(ctx, client_id, true);
    }

    fn commit_current_with_mode(
        &self,
        ctx: Option<&ITfContext>,
        client_id: u32,
        allow_async_end: bool,
    ) {
        if is_password_or_disabled_context(ctx) {
            self.state.borrow_mut().engine.reset();
            *self.comp_slot.borrow_mut() = None;
            return;
        }

        if self.has_non_empty_selection(ctx, client_id) {
            self.abandon_composition_preserving_selection(ctx, client_id);
            return;
        }

        let commit_info = {
            let mut st = self.state.borrow_mut();
            if st.engine.current_raw().is_empty() {
                None
            } else {
                let now_ms = st.now_ms();
                match st.engine.commit_boundary(None, now_ms) {
                    KeyAction::Commit {
                        text, switch_mode, ..
                    } => Some((text, switch_mode)),
                    _ => None,
                }
            }
        };

        if let Some((text, switch_mode)) = commit_info {
            if let Some(c) = ctx {
                let sess: ITfEditSession = CommitCompositionSession {
                    context: c.clone(),
                    comp_slot: Rc::clone(&self.comp_slot),
                    text_utf16: text.encode_utf16().collect(),
                    _dll_ref: DllRefGuard::new(),
                }
                .into();
                if !self.request_edit_sync(c, client_id, &sess) && allow_async_end {
                    self.end_active_composition(ctx, client_id);
                }
            } else if allow_async_end {
                self.end_active_composition(ctx, client_id);
            }
            if let Some(m) = switch_mode {
                self.sync_mode_ui(m);
            }
        } else if allow_async_end {
            self.end_active_composition(ctx, client_id);
        } else if let Some(c) = ctx {
            let has_comp = { self.comp_slot.borrow().is_some() };
            if has_comp {
                let sess: ITfEditSession = EndCompositionSession {
                    comp_slot: Rc::clone(&self.comp_slot),
                    _dll_ref: DllRefGuard::new(),
                }
                .into();
                let _ = self.request_edit_sync(c, client_id, &sess);
            }
        }
    }
}

impl Drop for VietTextService {
    fn drop(&mut self) {
        dec_dll_ref();
    }
}

impl ITfTextInputProcessor_Impl for VietTextService_Impl {
    fn Activate(&self, ptim: Option<&ITfThreadMgr>, tid: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            let Some(tm) = ptim else {
                return Ok(());
            };
            let display_attr_atom = unsafe {
                CoCreateInstance::<_, ITfCategoryMgr>(
                    &CLSID_TF_CategoryMgr,
                    None,
                    CLSCTX_INPROC_SERVER,
                )
                .ok()
                .and_then(|cat| cat.RegisterGUID(&GUID_DISPLAY_ATTR_VNKR).ok())
                .unwrap_or(0)
            };

            let (mode, langbar_handle) = {
                let mut st = self.state.borrow_mut();
                st.thread_mgr = Some(tm.clone());
                st.client_id = tid;
                st.display_attr_atom = display_attr_atom;
                st.reload_config_if_needed(true);
                st.apply_focus_context();
                (st.engine.mode(), Rc::clone(&st.langbar_handle))
            };
            langbar_handle.set_mode_vi(mode == LangMode::Vi);
            notify_tray_mode(mode);

            if let Ok(key_mgr) = tm.cast::<ITfKeystrokeMgr>() {
                let sink: ITfKeyEventSink = unsafe { self.cast()? };
                unsafe {
                    let _ = key_mgr.AdviseKeyEventSink(tid, &sink, TRUE);
                }
            }

            if let Ok(source) = tm.cast::<ITfSource>() {
                let tm_sink: ITfThreadMgrEventSink = unsafe { self.cast()? };
                let unk: IUnknown = tm_sink.cast()?;
                if let Ok(cookie) =
                    unsafe { source.AdviseSink(&ITfThreadMgrEventSink::IID, &unk) }
                {
                    self.state.borrow_mut().thread_sink_cookie = cookie;
                }
            }

            if let Ok(lb_mgr) = tm.cast::<ITfLangBarItemMgr>() {
                let btn: ITfLangBarItem = VnkrLangBarButton::new(langbar_handle).into();
                if unsafe { lb_mgr.AddItem(&btn) }.is_ok() {
                    self.state.borrow_mut().langbar_item = Some(btn);
                }
            }

            self.sync_preserved_key(false);
            Ok(())
        }));
        res.unwrap_or(Ok(()))
    }

    fn Deactivate(&self) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            self.sync_preserved_key(true);
            let (tm_opt, tid, cookie, lb_item) = {
                let mut st = self.state.borrow_mut();
                st.engine.reset();
                st.hotkey.reset();
                let tm = st.thread_mgr.take();
                let tid = st.client_id;
                let cookie = st.thread_sink_cookie;
                let lb = st.langbar_item.take();
                st.client_id = 0;
                st.thread_sink_cookie = TF_INVALID_COOKIE;
                st.display_attr_atom = 0;
                (tm, tid, cookie, lb)
            };

            *self.comp_slot.borrow_mut() = None;

            if let Some(tm) = tm_opt {
                if let Some(lb) = lb_item {
                    if let Ok(lb_mgr) = tm.cast::<ITfLangBarItemMgr>() {
                        unsafe {
                            let _ = lb_mgr.RemoveItem(&lb);
                        }
                    }
                }
                if let Ok(key_mgr) = tm.cast::<ITfKeystrokeMgr>() {
                    unsafe {
                        let _ = key_mgr.UnadviseKeyEventSink(tid);
                    }
                }
                if cookie != TF_INVALID_COOKIE {
                    if let Ok(source) = tm.cast::<ITfSource>() {
                        unsafe {
                            let _ = source.UnadviseSink(cookie);
                        }
                    }
                }
            }
            Ok(())
        }));
        res.unwrap_or(Ok(()))
    }
}

impl ITfTextInputProcessorEx_Impl for VietTextService_Impl {
    fn ActivateEx(&self, ptim: Option<&ITfThreadMgr>, tid: u32, _dwflags: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| self.Activate(ptim, tid)));
        res.unwrap_or(Ok(()))
    }
}

impl ITfKeyEventSink_Impl for VietTextService_Impl {
    fn OnSetFocus(&self, fforeground: BOOL) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            if fforeground.as_bool() {
                let mode = {
                    let mut st = self.state.borrow_mut();
                    st.reload_config_if_needed(true);
                    st.apply_focus_context();
                    st.engine.mode()
                };
                self.sync_preserved_key(false);
                self.sync_mode_ui(mode);
            } else {
                {
                    let mut st = self.state.borrow_mut();
                    st.hotkey.reset();
                    st.engine.reset();
                }
                *self.comp_slot.borrow_mut() = None;
            }
            Ok(())
        }));
        res.unwrap_or(Ok(()))
    }

    fn OnTestKeyDown(
        &self,
        pic: Option<&ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Result<BOOL> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<BOOL> {
            let vk = (wparam.0 & 0xFFFF) as u16;
            let ctrl_down = is_key_down_vk(VK_CONTROL.0 as i32)
                || is_key_down_vk(VK_LCONTROL.0 as i32)
                || is_key_down_vk(VK_RCONTROL.0 as i32)
                || is_ctrl_vk(vk);
            let alt_down = is_key_down_vk(VK_MENU.0 as i32)
                || is_key_down_vk(VK_LMENU.0 as i32)
                || is_key_down_vk(VK_RMENU.0 as i32)
                || is_alt_vk(vk)
                || ((lparam.0 & (1 << 29)) != 0);
            let win_down = is_key_down_vk(VK_LWIN.0 as i32)
                || is_key_down_vk(VK_RWIN.0 as i32)
                || is_win_vk(vk);

            // Check password / disabled context FIRST outside any RefCell borrow (COM safety invariant).
            let is_pw = is_password_or_disabled_context(pic);
            if is_pw {
                {
                    let mut st = self.state.borrow_mut();
                    st.engine.reset();
                    st.hotkey.reset();
                }
                *self.comp_slot.borrow_mut() = None;
                return Ok(FALSE);
            }

            let (
                enabled,
                client_id,
                has_raw,
                has_undo,
                hotkey_triggered,
                need_sync_pk,
                reloaded_mode,
            ) = {
                let mut st = self.state.borrow_mut();
                let reloaded_mode = st.reload_config_if_needed(false);
                let hk = st.app_config.toggle_hotkey;
                let pr_hk = st.app_config.proofread_hotkey;
                let shift_down = is_key_down_vk(VK_SHIFT.0 as i32)
                    || is_key_down_vk(VK_LSHIFT.0 as i32)
                    || is_key_down_vk(VK_RSHIFT.0 as i32)
                    || is_shift_vk(vk);
                let triggered = st.hotkey.on_key_down(hk, vk, alt_down, ctrl_down, win_down)
                    || (st.app_config.enabled
                        && matches_proofread_key(
                            pr_hk, vk, ctrl_down, alt_down, shift_down, win_down,
                        ));
                let need_sync = st.preserved_hotkey != Some(hk)
                    || st.preserved_proofread_hotkey != Some(pr_hk);
                (
                    st.app_config.enabled,
                    st.client_id,
                    !st.engine.current_raw().is_empty(),
                    st.engine.has_pending_undo(),
                    triggered,
                    need_sync,
                    reloaded_mode,
                )
            };
            if let Some(new_mode) = reloaded_mode {
                self.sync_mode_ui(new_mode);
            }
            if need_sync_pk {
                self.sync_preserved_key(false);
            }
            let has_comp = self.comp_slot.borrow().is_some();

            if hotkey_triggered {
                return Ok(TRUE);
            }

            if !enabled {
                if has_raw || has_comp {
                    self.commit_current_if_any(pic, client_id);
                }
                return Ok(FALSE);
            }

            if is_modifier_vk(vk) {
                return Ok(FALSE);
            }

            if ctrl_down && !alt_down && !win_down {
                {
                    let mut st = self.state.borrow_mut();
                    st.suppress_recompose = true;
                    st.engine.clear_pending_undo();
                    st.hotkey.reset();
                }
                return Ok(BOOL::from(should_eat_ctrl_shortcut(
                    ctrl_down, alt_down, win_down, vk, has_raw, has_comp,
                )));
            }

            // Alt+key or Win+key shortcuts (e.g., Alt+Tab, Win+Space) pass through untouched.
            if alt_down || win_down {
                self.state.borrow_mut().suppress_recompose = true;
                if has_raw || has_comp {
                    self.commit_current_with_mode(pic, client_id, false);
                }
                return Ok(FALSE);
            }

            if vk == VK_RETURN.0 || is_navigation_or_commit_vk(vk) {
                if vk == VK_RETURN.0 || vk == VK_DELETE.0 {
                    self.state.borrow_mut().suppress_recompose = true;
                }
                if has_raw || has_comp {
                    let has_sel = self.has_non_empty_selection(pic, client_id);
                    if has_sel {
                        self.abandon_composition_preserving_selection(pic, client_id);
                        return Ok(FALSE);
                    }
                    return Ok(BOOL::from(should_eat_navigation_or_enter(
                        vk, has_raw, has_comp, has_sel,
                    )));
                }
                return Ok(FALSE);
            }

            if vk == VK_BACK.0 {
                if has_raw || has_undo || has_comp {
                    let has_sel = self.has_non_empty_selection(pic, client_id);
                    if has_sel {
                        self.abandon_composition_preserving_selection(pic, client_id);
                        return Ok(FALSE);
                    }
                    self.state.borrow_mut().suppress_recompose = false;
                    return Ok(BOOL::from(should_eat_backspace(has_raw, has_undo, has_sel)));
                }
                self.state.borrow_mut().suppress_recompose = false;
                return Ok(FALSE);
            }
            if vk == VK_ESCAPE.0 {
                self.state.borrow_mut().suppress_recompose = true;
                let has_double_esc = {
                    let st = self.state.borrow();
                    !has_raw && st.now_ms().saturating_sub(st.last_escape_ms) <= 800 && st.last_escaped_word.is_some()
                };
                if has_double_esc {
                    self.state.borrow_mut().check_double_escape_learn(is_pw);
                }
                return Ok(BOOL::from(has_raw));
            }

            // Printable key test: eat if buffer is non-empty, char starts a token, or legacy 0x042A layout would mangle US ASCII keys.
            if let Some(ch) = translate_vk_to_char(vk, lparam) {
                if !ch.is_control() {
                    if has_raw {
                        return Ok(TRUE);
                    }
                    let starts_token = ch.is_ascii_alphabetic()
                        || ch.is_ascii_digit()
                        || matches!(
                            ch,
                            '/' | '\\' | '~' | '@' | '-' | '.' | '_' | '$' | '#' | '`'
                        );
                    if starts_token || (ch.is_ascii_graphic() && is_legacy_vi_layout_active()) {
                        return Ok(TRUE);
                    }
                    return Ok(FALSE);
                }
            }

            Ok(FALSE)
        }));
        res.unwrap_or(Ok(FALSE))
    }

    fn OnTestKeyUp(
        &self,
        _pic: Option<&ITfContext>,
        wparam: WPARAM,
        _lparam: LPARAM,
    ) -> Result<BOOL> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<BOOL> {
            let vk = (wparam.0 & 0xFFFF) as u16;
            let handle = {
                let st = self.state.borrow();
                st.hotkey
                    .should_handle_key_up(st.app_config.toggle_hotkey, vk)
            };
            Ok(BOOL::from(handle))
        }));
        res.unwrap_or(Ok(FALSE))
    }

    fn OnKeyDown(
        &self,
        pic: Option<&ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Result<BOOL> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<BOOL> {
            let vk = (wparam.0 & 0xFFFF) as u16;
            let ctrl_down = is_key_down_vk(VK_CONTROL.0 as i32)
                || is_key_down_vk(VK_LCONTROL.0 as i32)
                || is_key_down_vk(VK_RCONTROL.0 as i32)
                || is_ctrl_vk(vk);
            let alt_down = is_key_down_vk(VK_MENU.0 as i32)
                || is_key_down_vk(VK_LMENU.0 as i32)
                || is_key_down_vk(VK_RMENU.0 as i32)
                || is_alt_vk(vk)
                || ((lparam.0 & (1 << 29)) != 0);
            let win_down = is_key_down_vk(VK_LWIN.0 as i32)
                || is_key_down_vk(VK_RWIN.0 as i32)
                || is_win_vk(vk);

            // Check password / disabled context FIRST before ANY hotkey, Telex, VNI, or number-row logic.
            let is_pw = is_password_or_disabled_context(pic);
            if is_pw {
                {
                    let mut st = self.state.borrow_mut();
                    st.engine.reset();
                    st.hotkey.reset();
                }
                *self.comp_slot.borrow_mut() = None;
                return Ok(FALSE);
            }

            let (is_alt_hotkey, is_proofread_hk, enabled, client_id) = {
                let st = self.state.borrow();
                let shift_down = is_key_down_vk(VK_SHIFT.0 as i32)
                    || is_key_down_vk(VK_LSHIFT.0 as i32)
                    || is_key_down_vk(VK_RSHIFT.0 as i32)
                    || is_shift_vk(vk);
                let is_hk = match st.app_config.toggle_hotkey {
                    ToggleHotkey::AltZ => alt_down && !ctrl_down && !win_down && vk == ('Z' as u16),
                    ToggleHotkey::AltGrave => {
                        alt_down && !ctrl_down && !win_down && vk == VK_OEM_3.0
                    }
                    ToggleHotkey::CtrlShift => false,
                };
                let is_pr = st.app_config.enabled
                    && matches_proofread_key(
                        st.app_config.proofread_hotkey,
                        vk,
                        ctrl_down,
                        alt_down,
                        shift_down,
                        win_down,
                    );
                (is_hk, is_pr, st.app_config.enabled, st.client_id)
            };

            if is_proofread_hk {
                self.run_proofread_hybrid(pic);
                return Ok(TRUE);
            }

            if is_alt_hotkey {
                self.commit_current_if_any(pic, client_id);
                let toggled = {
                    let mut st = self.state.borrow_mut();
                    let now_ms = st.now_ms();
                    if now_ms.saturating_sub(st.last_alt_toggle_ms) < 40 {
                        None
                    } else {
                        st.last_alt_toggle_ms = now_ms;
                        st.suppress_recompose = true;
                        let next = match st.engine.mode() {
                            LangMode::Vi => LangMode::En,
                            LangMode::En => LangMode::Vi,
                        };
                        st.engine.set_manual_mode(next, now_ms);
                        let exe = st.exe_name.clone();
                        st.logger.log_event(&exe, false, "hotkey_toggle", 0, "");
                        Some(next)
                    }
                };
                if let Some(new_mode) = toggled {
                    self.sync_mode_ui(new_mode);
                }
                return Ok(TRUE);
            }
            if !enabled {
                return Ok(FALSE);
            }
            if ctrl_down && !alt_down && !win_down && !is_modifier_vk(vk) {
                self.state.borrow_mut().suppress_recompose = true;
                let has_raw_or_comp = {
                    let st = self.state.borrow();
                    !st.engine.current_raw().is_empty()
                } || self.comp_slot.borrow().is_some();
                if has_raw_or_comp {
                    self.commit_current_if_any(pic, client_id);
                    {
                        let mut st = self.state.borrow_mut();
                        st.engine.clear_pending_undo();
                        st.hotkey.reset();
                    }
                    replay_key(vk, lparam, true);
                    return Ok(TRUE);
                }
                return Ok(FALSE);
            }
            if ctrl_down || alt_down || win_down {
                return Ok(FALSE);
            }

            let Some(ctx) = pic else {
                return Ok(FALSE);
            };

            if vk == VK_BACK.0 {
                if self.has_non_empty_selection(pic, client_id) {
                    self.abandon_composition_preserving_selection(pic, client_id);
                    return Ok(FALSE);
                }
            } else if vk == VK_RETURN.0 || is_navigation_or_commit_vk(vk) {
                if vk == VK_RETURN.0 || vk == VK_DELETE.0 {
                    self.state.borrow_mut().suppress_recompose = true;
                }
                // Reset internal line ring-buffer on caret navigation / Enter / Tab / Delete (Mốc 2.2).
                self.state.borrow_mut().line_ring_buffer.clear();
                let has_raw_or_comp = {
                    let st = self.state.borrow();
                    !st.engine.current_raw().is_empty()
                } || self.comp_slot.borrow().is_some();
                if has_raw_or_comp {
                    self.commit_current_if_any(pic, client_id);
                    replay_key(vk, lparam, false);
                    return Ok(TRUE);
                }
                return Ok(FALSE);
            } else if vk != VK_ESCAPE.0 {
                let has_raw_or_comp = {
                    let st = self.state.borrow();
                    !st.engine.current_raw().is_empty()
                } || self.comp_slot.borrow().is_some();
                if has_raw_or_comp && self.has_non_empty_selection(pic, client_id) {
                    self.abandon_composition_preserving_selection(pic, client_id);
                }
            }

            let t0 = Instant::now();
            let translated_char = translate_vk_to_char(vk, lparam);

            if vk != VK_BACK.0 && vk != VK_ESCAPE.0 {
                if let Some(ch) = translated_char {
                    let (can_try_recompose, suppress_ascii_recompose) = {
                        let st = self.state.borrow();
                        let valid_key = match st.app_config.input_method {
                            ConfigInputMethod::Telex => matches!(
                                ch.to_ascii_lowercase(),
                                's' | 'f' | 'r' | 'x' | 'j' | 'z' | 'w' | 'a' | 'e' | 'o' | 'd'
                            ),
                            ConfigInputMethod::Vni => ch.is_ascii_digit(),
                        };
                        (
                            st.engine.current_raw().is_empty()
                                && st.engine.mode() == LangMode::Vi
                                && valid_key,
                            st.suppress_recompose,
                        )
                    };
                    if can_try_recompose {
                        let peek_res = Rc::new(RefCell::new(None));
                        let peek_sess: ITfEditSession = PeekWordBeforeCaretSession {
                            context: ctx.clone(),
                            result: Rc::clone(&peek_res),
                            _dll_ref: DllRefGuard::new(),
                        }
                        .into();
                        self.request_edit_read(ctx, client_id, peek_sess);
                        let peek_word_opt = { peek_res.borrow_mut().take() };
                        if let Some((left_word, replace_len_utf16)) = peek_word_opt {
                            // True TSF Reconversion (Mốc 2.3): allow fixing already-accented Vietnamese
                            // words (`sữa` + `r` -> `sửa`) even after mouse click, while never recomposing
                            // plain ASCII words (e.g. `code` + `r`) when `suppress_recompose` is active.
                            if !suppress_ascii_recompose || has_vietnamese_diacritic(&left_word) {
                                let recompose_act = {
                                    let mut st = self.state.borrow_mut();
                                    st.engine.try_recompose_word(&left_word, ch)
                                };
                                if let Some(KeyAction::UpdateComposition { text, .. }) = recompose_act {
                                    let comp_sink = self.comp_sink()?;
                                    let (atom, exe_name, should_log) = {
                                        let st = self.state.borrow();
                                        let atom = if st.app_config.show_underline {
                                            0
                                        } else {
                                            st.display_attr_atom
                                        };
                                        (atom, st.exe_name.clone(), st.logger.is_enabled())
                                    };
                                    if should_log {
                                        let latency_us = t0.elapsed().as_micros() as u64;
                                        self.state.borrow().logger.log_event(
                                            &exe_name,
                                            is_pw,
                                            "recompose",
                                            latency_us,
                                            "comp",
                                        );
                                    }
                                    let sess: ITfEditSession = RecomposeBeforeCaretSession {
                                        context: ctx.clone(),
                                        comp_slot: Rc::clone(&self.comp_slot),
                                        comp_sink,
                                        replace_len_utf16,
                                        text_utf16: text.encode_utf16().collect(),
                                        display_attr_atom: atom,
                                        _dll_ref: DllRefGuard::new(),
                                    }
                                    .into();
                                    self.request_edit(ctx, client_id, sess);
                                    return Ok(TRUE);
                                }
                            }
                        }
                    }

                    // TSF Lookback (Mốc 2.2): when starting a new word in Vi mode, peek 1–2 preceding
                    // words via `ITfRange` (falling back to the internal line ring-buffer for Terminal/Electron).
                    let starting_new_word = {
                        let st = self.state.borrow();
                        st.engine.current_raw().is_empty()
                            && st.engine.mode() == LangMode::Vi
                            && ch.is_ascii_alphabetic()
                    };
                    if starting_new_word {
                        let ctx_res = Rc::new(RefCell::new(None));
                        let ctx_sess: ITfEditSession = PeekContextBeforeCaretSession {
                            context: ctx.clone(),
                            result: Rc::clone(&ctx_res),
                            _dll_ref: DllRefGuard::new(),
                        }
                        .into();
                        self.request_edit_read(ctx, client_id, ctx_sess);
                        let peeked = { ctx_res.borrow_mut().take() };
                        let mut st = self.state.borrow_mut();
                        let (p2, p1) = peeked.unwrap_or_else(|| st.fallback_last_two_words());
                        st.engine.set_lookback_context(p2.as_deref(), p1.as_deref());
                    }
                }
            }

            let (action, mode_after, exe_name, should_log, display_attr_atom) = {
                let mut st = self.state.borrow_mut();
                let action = if vk == VK_BACK.0 {
                    st.engine.process_backspace()
                } else if vk == VK_ESCAPE.0 {
                    st.suppress_recompose = true;
                    let esc_raw = st.engine.current_raw().to_string();
                    if esc_raw.is_empty() {
                        st.check_double_escape_learn(is_pw);
                        KeyAction::PassThrough
                    } else {
                        let act = st.engine.escape_restore();
                        st.record_escape_and_maybe_learn(&esc_raw, is_pw);
                        act
                    }
                } else if let Some(ch) = translated_char {
                    st.suppress_recompose = false;
                    let now_ms = st.now_ms();
                    st.engine.process_char(ch, now_ms)
                } else {
                    KeyAction::PassThrough
                };
                let mode_after = st.engine.mode();
                let exe = st.exe_name.clone();
                let log_on = st.logger.is_enabled();
                let atom = if st.app_config.show_underline {
                    0
                } else {
                    st.display_attr_atom
                };
                (action, mode_after, exe, log_on, atom)
            };

            let latency_us = t0.elapsed().as_micros() as u64;
            if should_log {
                let detail = match &action {
                    KeyAction::PassThrough => "pass",
                    KeyAction::UpdateComposition { .. } => "comp",
                    KeyAction::Commit { .. } => "commit",
                    KeyAction::UndoLast { .. } => "undo",
                };
                self.state
                    .borrow()
                    .logger
                    .log_event(&exe_name, is_pw, "keydown", latency_us, detail);
            }

            match action {
                KeyAction::PassThrough => {
                    if let Some(ch) = translated_char {
                        if ch.is_ascii_graphic() && is_legacy_vi_layout_active() {
                            let mut buf = [0u16; 2];
                            let utf16 = ch.encode_utf16(&mut buf).to_vec();
                            let sess: ITfEditSession = CommitCompositionSession {
                                context: ctx.clone(),
                                comp_slot: Rc::clone(&self.comp_slot),
                                text_utf16: utf16,
                                _dll_ref: DllRefGuard::new(),
                            }
                            .into();
                            self.request_edit(ctx, client_id, sess);
                            return Ok(TRUE);
                        }
                    }
                    Ok(FALSE)
                }
                KeyAction::UpdateComposition { text, .. } => {
                    let comp_sink = self.comp_sink()?;
                    let sess: ITfEditSession = UpdateCompositionSession {
                        context: ctx.clone(),
                        comp_slot: Rc::clone(&self.comp_slot),
                        comp_sink,
                        text_utf16: text.encode_utf16().collect(),
                        display_attr_atom,
                        _dll_ref: DllRefGuard::new(),
                    }
                    .into();
                    self.request_edit(ctx, client_id, sess);
                    Ok(TRUE)
                }
                KeyAction::Commit {
                    text, switch_mode, ..
                } => {
                    self.state.borrow_mut().record_committed_text_to_ring(&text);
                    let sess: ITfEditSession = CommitCompositionSession {
                        context: ctx.clone(),
                        comp_slot: Rc::clone(&self.comp_slot),
                        text_utf16: text.encode_utf16().collect(),
                        _dll_ref: DllRefGuard::new(),
                    }
                    .into();
                    self.request_edit(ctx, client_id, sess);
                    if let Some(m) = switch_mode {
                        self.sync_mode_ui(m);
                    } else {
                        self.sync_mode_ui(mode_after);
                    }
                    Ok(TRUE)
                }
                KeyAction::UndoLast {
                    replace_len_utf16,
                    replacement,
                    restored_mode,
                } => {
                    let sess: ITfEditSession = UndoLastSession {
                        context: ctx.clone(),
                        comp_slot: Rc::clone(&self.comp_slot),
                        replace_len_utf16,
                        replacement_utf16: replacement.encode_utf16().collect(),
                        _dll_ref: DllRefGuard::new(),
                    }
                    .into();
                    self.request_edit(ctx, client_id, sess);
                    if let Some(m) = restored_mode {
                        self.sync_mode_ui(m);
                    }
                    Ok(TRUE)
                }
            }
        }));
        res.unwrap_or(Ok(FALSE))
    }

    fn OnKeyUp(&self, pic: Option<&ITfContext>, wparam: WPARAM, _lparam: LPARAM) -> Result<BOOL> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<BOOL> {
            let vk = (wparam.0 & 0xFFFF) as u16;
            let (should_toggle, client_id) = {
                let mut st = self.state.borrow_mut();
                let hk = st.app_config.toggle_hotkey;
                (st.hotkey.on_key_up(hk, vk), st.client_id)
            };

            if should_toggle {
                self.commit_current_if_any(pic, client_id);
                let new_mode = {
                    let mut st = self.state.borrow_mut();
                    let next = match st.engine.mode() {
                        LangMode::Vi => LangMode::En,
                        LangMode::En => LangMode::Vi,
                    };
                    let now_ms = st.now_ms();
                    st.engine.set_manual_mode(next, now_ms);
                    let exe = st.exe_name.clone();
                    st.logger.log_event(&exe, false, "ctrl_shift_toggle", 0, "");
                    next
                };
                self.sync_mode_ui(new_mode);
            }
            Ok(FALSE)
        }));
        res.unwrap_or(Ok(FALSE))
    }

    fn OnPreservedKey(&self, pic: Option<&ITfContext>, rguid: *const GUID) -> Result<BOOL> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<BOOL> {
            if rguid.is_null() {
                return Ok(FALSE);
            }
            let guid = unsafe { *rguid };
            let (matched_toggle, matched_proofread, enabled, client_id) = {
                let st = self.state.borrow();
                let m_toggle = match st.app_config.toggle_hotkey {
                    ToggleHotkey::AltZ => guid == GUID_PRESERVEDKEY_ALT_Z,
                    ToggleHotkey::AltGrave => guid == GUID_PRESERVEDKEY_ALT_GRAVE,
                    ToggleHotkey::CtrlShift => false,
                };
                let m_pr = st.app_config.proofread_hotkey != ProofreadHotkey::Disabled
                    && guid == GUID_PRESERVEDKEY_PROOFREAD;
                (m_toggle, m_pr, st.app_config.enabled, st.client_id)
            };
            if !enabled || is_password_or_disabled_context(pic) {
                return Ok(FALSE);
            }
            if matched_proofread {
                self.run_proofread_hybrid(pic);
                return Ok(TRUE);
            }
            if !matched_toggle {
                return Ok(FALSE);
            }
            self.commit_current_if_any(pic, client_id);
            let new_mode = {
                let mut st = self.state.borrow_mut();
                let next = match st.engine.mode() {
                    LangMode::Vi => LangMode::En,
                    LangMode::En => LangMode::Vi,
                };
                let now_ms = st.now_ms();
                st.last_alt_toggle_ms = now_ms;
                st.suppress_recompose = true;
                st.engine.set_manual_mode(next, now_ms);
                let exe = st.exe_name.clone();
                st.logger
                    .log_event(&exe, false, "preserved_hotkey_toggle", 0, "");
                next
            };
            self.sync_mode_ui(new_mode);
            Ok(TRUE)
        }));
        res.unwrap_or(Ok(FALSE))
    }
}

impl ITfCompositionSink_Impl for VietTextService_Impl {
    fn OnCompositionTerminated(
        &self,
        _ecwrite: u32,
        _pcomposition: Option<&ITfComposition>,
    ) -> Result<()> {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let had_active_comp = self.comp_slot.borrow_mut().take().is_some();
            if had_active_comp {
                self.state.borrow_mut().engine.reset();
            }
        }));
        Ok(())
    }
}

impl ITfThreadMgrEventSink_Impl for VietTextService_Impl {
    fn OnInitDocumentMgr(&self, _pdim: Option<&ITfDocumentMgr>) -> Result<()> {
        let _ = catch_unwind(AssertUnwindSafe(|| {}));
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, _pdim: Option<&ITfDocumentMgr>) -> Result<()> {
        let _ = catch_unwind(AssertUnwindSafe(|| {}));
        Ok(())
    }

    fn OnSetFocus(
        &self,
        _pdimfocus: Option<&ITfDocumentMgr>,
        _pdimprevfocus: Option<&ITfDocumentMgr>,
    ) -> Result<()> {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let mode = {
                let mut st = self.state.borrow_mut();
                st.engine.reset();
                st.hotkey.reset();
                st.line_ring_buffer.clear();
                st.suppress_recompose = false;
                st.reload_config_if_needed(true);
                st.apply_focus_context();
                st.engine.mode()
            };
            *self.comp_slot.borrow_mut() = None;
            self.sync_preserved_key(false);
            self.sync_mode_ui(mode);
        }));
        Ok(())
    }

    fn OnPushContext(&self, _pic: Option<&ITfContext>) -> Result<()> {
        let _ = catch_unwind(AssertUnwindSafe(|| {}));
        Ok(())
    }

    fn OnPopContext(&self, _pic: Option<&ITfContext>) -> Result<()> {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            *self.comp_slot.borrow_mut() = None;
            self.state.borrow_mut().engine.reset();
        }));
        Ok(())
    }
}

impl ITfDisplayAttributeProvider_Impl for VietTextService_Impl {
    fn EnumDisplayAttributeInfo(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(VnkrEnumDisplayAttributeInfo::new().into())
    }

    fn GetDisplayAttributeInfo(&self, guid: *const GUID) -> Result<ITfDisplayAttributeInfo> {
        if guid.is_null() {
            return Err(Error::from_hresult(E_INVALIDARG));
        }
        if unsafe { *guid } == GUID_DISPLAY_ATTR_VNKR {
            Ok(VnkrDisplayAttributeInfo.into())
        } else {
            Err(Error::from_hresult(E_INVALIDARG))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_shift_chord_ignores_ctrl_shift_c_and_toggles_on_clean_release() {
        let mut hk = HotkeyTracker::default();
        assert!(!hk.on_key_down(ToggleHotkey::CtrlShift, VK_CONTROL.0, false, true, false));
        assert!(!hk.on_key_down(ToggleHotkey::CtrlShift, VK_SHIFT.0, false, true, false));
        assert!(!hk.on_key_down(ToggleHotkey::CtrlShift, 'C' as u16, false, true, false));
        assert!(hk.should_handle_key_up(ToggleHotkey::CtrlShift, VK_SHIFT.0));
        assert!(!hk.on_key_up(ToggleHotkey::CtrlShift, VK_SHIFT.0));
        assert!(!hk.on_key_up(ToggleHotkey::CtrlShift, VK_CONTROL.0));
        assert!(!hk.should_handle_key_up(ToggleHotkey::CtrlShift, VK_CONTROL.0));

        // Clean Ctrl + Shift press and release toggles once
        assert!(!hk.on_key_down(ToggleHotkey::CtrlShift, VK_CONTROL.0, false, true, false));
        assert!(!hk.on_key_down(ToggleHotkey::CtrlShift, VK_SHIFT.0, false, true, false));
        assert!(hk.should_handle_key_up(ToggleHotkey::CtrlShift, VK_SHIFT.0));
        assert!(hk.on_key_up(ToggleHotkey::CtrlShift, VK_SHIFT.0));
        assert!(!hk.on_key_up(ToggleHotkey::CtrlShift, VK_CONTROL.0));

        // Unrelated keys and non-CtrlShift mode do not claim OnTestKeyUp
        assert!(!hk.should_handle_key_up(ToggleHotkey::CtrlShift, 'A' as u16));
        assert!(!hk.should_handle_key_up(ToggleHotkey::AltZ, VK_SHIFT.0));
    }

    #[test]
    fn ctrl_shift_rejects_alt_or_win_modifiers() {
        let mut hk = HotkeyTracker::default();
        assert!(!hk.on_key_down(ToggleHotkey::CtrlShift, VK_CONTROL.0, true, true, false));
        assert!(!hk.on_key_down(ToggleHotkey::CtrlShift, VK_SHIFT.0, true, true, false));
        assert!(!hk.on_key_up(ToggleHotkey::CtrlShift, VK_SHIFT.0));
        assert!(!hk.on_key_up(ToggleHotkey::CtrlShift, VK_CONTROL.0));

        assert!(!hk.on_key_down(ToggleHotkey::CtrlShift, VK_CONTROL.0, false, true, true));
        assert!(!hk.on_key_down(ToggleHotkey::CtrlShift, VK_SHIFT.0, false, true, true));
        assert!(!hk.on_key_up(ToggleHotkey::CtrlShift, VK_SHIFT.0));
        assert!(!hk.on_key_up(ToggleHotkey::CtrlShift, VK_CONTROL.0));
    }

    #[test]
    fn alt_z_and_alt_grave_hotkeys_match_only_without_ctrl_or_win() {
        let mut hk = HotkeyTracker::default();
        assert!(hk.on_key_down(ToggleHotkey::AltZ, 'Z' as u16, true, false, false));
        assert!(!hk.on_key_down(ToggleHotkey::AltZ, 'Z' as u16, true, true, false));
        assert!(!hk.on_key_down(ToggleHotkey::AltZ, 'Z' as u16, true, false, true));
        assert!(hk.on_key_down(ToggleHotkey::AltGrave, VK_OEM_3.0, true, false, false));
        assert!(!hk.on_key_down(ToggleHotkey::AltGrave, VK_OEM_3.0, true, false, true));
    }

    #[test]
    fn engine_config_maps_w_to_u_horn_and_pause_secs() {
        let mut cfg = AppConfig::default();
        let mapped_default = to_engine_config(&cfg);
        assert!(mapped_default.w_to_u_horn);
        assert_eq!(mapped_default.pause_auto_secs, cfg.pause_auto_secs);

        cfg.w_to_u_horn = false;
        cfg.pause_auto_secs = 9;
        cfg.smart_predict = true;
        let mapped = to_engine_config(&cfg);
        assert!(!mapped.w_to_u_horn);
        assert!(mapped.smart_predict);
        assert_eq!(mapped.pause_auto_secs, 9);
    }

    #[test]
    fn backspace_never_eaten_when_selection_is_non_empty() {
        assert!(!should_eat_backspace(true, false, true));
        assert!(!should_eat_backspace(true, true, true));
        assert!(!should_eat_backspace(false, true, true));
        assert!(should_eat_backspace(true, false, false));
        assert!(should_eat_backspace(false, true, false));
        assert!(!should_eat_backspace(false, false, false));
    }

    #[test]
    fn modifier_vk_helpers_detect_ctrl_alt_win() {
        assert!(is_ctrl_vk(VK_CONTROL.0));
        assert!(is_ctrl_vk(VK_LCONTROL.0));
        assert!(is_ctrl_vk(VK_RCONTROL.0));
        assert!(!is_ctrl_vk('A' as u16));

        assert!(is_alt_vk(VK_MENU.0));
        assert!(is_alt_vk(VK_LMENU.0));
        assert!(is_alt_vk(VK_RMENU.0));
        assert!(!is_alt_vk('A' as u16));

        assert!(is_win_vk(VK_LWIN.0));
        assert!(is_win_vk(VK_RWIN.0));
        assert!(!is_win_vk('A' as u16));
    }

    #[test]
    fn ctrl_shortcut_eaten_when_composing_and_excludes_modifiers() {
        assert!(should_eat_ctrl_shortcut(true, false, false, 'A' as u16, true, false));
        assert!(should_eat_ctrl_shortcut(true, false, false, 'A' as u16, false, true));
        assert!(!should_eat_ctrl_shortcut(true, false, false, 'A' as u16, false, false));
        assert!(!should_eat_ctrl_shortcut(true, false, false, VK_CONTROL.0, true, true));
        assert!(!should_eat_ctrl_shortcut(true, false, false, VK_SHIFT.0, true, true));
        assert!(!should_eat_ctrl_shortcut(true, true, false, 'A' as u16, true, true));
        assert!(!should_eat_ctrl_shortcut(true, false, true, 'A' as u16, true, true));
    }

    #[test]
    fn navigation_and_enter_eaten_only_when_composing_without_selection() {
        assert!(!is_navigation_or_commit_vk(VK_RETURN.0));
        assert!(is_navigation_or_commit_vk(VK_DELETE.0));
        assert!(is_navigation_or_commit_vk(VK_HOME.0));
        assert!(should_eat_navigation_or_enter(VK_RETURN.0, true, false, false));
        assert!(should_eat_navigation_or_enter(VK_RETURN.0, false, true, false));
        assert!(should_eat_navigation_or_enter(VK_DELETE.0, true, true, false));
        assert!(should_eat_navigation_or_enter(VK_LEFT.0, true, false, false));
        assert!(!should_eat_navigation_or_enter(VK_RETURN.0, true, true, true));
        assert!(!should_eat_navigation_or_enter(VK_DELETE.0, true, true, true));
        assert!(!should_eat_navigation_or_enter('A' as u16, true, true, false));
        assert!(!should_eat_navigation_or_enter(VK_RETURN.0, false, false, false));
    }
}
