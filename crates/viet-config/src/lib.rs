//! Configuration, mode resolution, and diagnostic logging for VietRustIME.
//!
//! Pure `std` implementation: hand-written TOML serialization/parsing, atomic
//! persistence, file-change watching, and a size-rotating diagnostic logger.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn config_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub const CONFIG_RELOAD_EVENT_NAME: &str = "Local\\VNKR_ConfigReload";

pub const MAX_LOG_BYTES: u64 = 1_048_576;
pub const MAX_CONFIG_BYTES: u64 = 262_144;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigLang {
    Vi,
    En,
}

impl ConfigLang {
    pub fn as_str(self) -> &'static str {
        match self {
            ConfigLang::Vi => "Vi",
            ConfigLang::En => "En",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "vi" => Some(ConfigLang::Vi),
            "en" => Some(ConfigLang::En),
            _ => None,
        }
    }
}

/// Built-in Remote Desktop / VDI clients that must default to `En` so remote keystrokes stay unmodified.
pub const REMOTE_DESKTOP_EXES: &[&str] = &[
    "mstsc.exe",
    "vmconnect.exe",
    "vmware-remotemks.exe",
    "anydesk.exe",
    "teamviewer.exe",
    "parsec.exe",
    "vncviewer.exe",
    "rdcman.exe",
    "msrdc.exe",
];

pub fn is_remote_desktop_exe(exe_lower: &str) -> bool {
    let name = exe_lower.trim().to_ascii_lowercase();
    REMOTE_DESKTOP_EXES.iter().any(|&r| r == name)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleHotkey {
    CtrlShift,
    AltZ,
    AltGrave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMethod {
    Telex,
    Vni,
}

impl InputMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            InputMethod::Telex => "Telex",
            InputMethod::Vni => "Vni",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "telex" => Some(InputMethod::Telex),
            "vni" => Some(InputMethod::Vni),
            _ => None,
        }
    }
}

impl ToggleHotkey {
    pub fn as_str(self) -> &'static str {
        match self {
            ToggleHotkey::CtrlShift => "CtrlShift",
            ToggleHotkey::AltZ => "AltZ",
            ToggleHotkey::AltGrave => "AltGrave",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let normalized = s.trim().replace('+', "").to_ascii_lowercase();
        match normalized.as_str() {
            "ctrlshift" => Some(ToggleHotkey::CtrlShift),
            "altz" => Some(ToggleHotkey::AltZ),
            "altgrave" | "alt`" => Some(ToggleHotkey::AltGrave),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofreadHotkey {
    CtrlAltV,
    CtrlAltS,
    AltShiftV,
    Disabled,
}

impl ProofreadHotkey {
    pub fn as_str(self) -> &'static str {
        match self {
            ProofreadHotkey::CtrlAltV => "CtrlAltV",
            ProofreadHotkey::CtrlAltS => "CtrlAltS",
            ProofreadHotkey::AltShiftV => "AltShiftV",
            ProofreadHotkey::Disabled => "Disabled",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let normalized = s.trim().replace('+', "").to_ascii_lowercase();
        match normalized.as_str() {
            "ctrlaltv" => Some(ProofreadHotkey::CtrlAltV),
            "ctrlalts" => Some(ProofreadHotkey::CtrlAltS),
            "altshiftv" => Some(ProofreadHotkey::AltShiftV),
            "disabled" | "none" | "off" => Some(ProofreadHotkey::Disabled),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub enabled: bool,
    pub default_mode: ConfigLang,
    pub input_method: InputMethod,
    pub auto_switch: bool,
    pub pause_auto_secs: u64,
    pub modern_orthography: bool,
    pub spell_check: bool,
    pub restore_on_invalid: bool,
    pub typo_repair: bool,
    pub teencode: bool,
    pub w_to_u_horn: bool,
    pub toggle_hotkey: ToggleHotkey,
    pub auto_start: bool,
    pub diagnostic_log: bool,
    pub show_underline: bool,
    pub auto_check_update: bool,
    pub smart_predict: bool,
    pub proofread_hotkey: ProofreadHotkey,
    pub skipped_version: String,
    pub per_app: BTreeMap<String, ConfigLang>,
    pub per_site: BTreeMap<String, ConfigLang>,
    pub per_title: BTreeMap<String, ConfigLang>,
    pub macros: BTreeMap<String, String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_mode: ConfigLang::Vi,
            input_method: InputMethod::Telex,
            auto_switch: true,
            pause_auto_secs: 5,
            modern_orthography: false,
            spell_check: true,
            restore_on_invalid: true,
            typo_repair: true,
            teencode: true,
            w_to_u_horn: true,
            toggle_hotkey: ToggleHotkey::CtrlShift,
            auto_start: true,
            diagnostic_log: false,
            show_underline: false,
            auto_check_update: true,
            smart_predict: false,
            proofread_hotkey: ProofreadHotkey::CtrlAltV,
            skipped_version: String::new(),
            per_app: BTreeMap::new(),
            per_site: BTreeMap::new(),
            per_title: BTreeMap::new(),
            macros: BTreeMap::new(),
        }
    }
}

pub fn data_dir() -> PathBuf {
    match std::env::var_os("LOCALAPPDATA") {
        Some(base) if !base.is_empty() => PathBuf::from(base).join("VNKR"),
        _ => std::env::temp_dir().join("VNKR"),
    }
}

fn legacy_config_path() -> PathBuf {
    match std::env::var_os("LOCALAPPDATA") {
        Some(base) if !base.is_empty() => PathBuf::from(base).join("VietRustIME").join("config.toml"),
        _ => std::env::temp_dir().join("VietRustIME").join("config.toml"),
    }
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.toml")
}

pub fn debug_log_path() -> PathBuf {
    data_dir().join("debug.log")
}

pub fn learned_whitelist_path() -> PathBuf {
    data_dir().join("learned_whitelist.toml")
}

pub const MAX_LEARNED_WORDS: usize = 5_000;

/// Zero-cloud adaptive whitelist persisted at `%LOCALAPPDATA%\VNKR\learned_whitelist.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LearnedWhitelist {
    pub words: std::collections::BTreeSet<String>,
}

impl LearnedWhitelist {
    pub fn from_toml(input: &str) -> Self {
        let mut words = std::collections::BTreeSet::new();
        for line in input.lines() {
            let trimmed = strip_comment(line).trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("words") {
                if let Some(arr) = rest.trim_start().strip_prefix('=') {
                    let inner = arr.trim().trim_start_matches('[').trim_end_matches(']');
                    for item in inner.split(',') {
                        let w = item.trim().trim_matches('"').trim_matches('\'').to_ascii_lowercase();
                        if !w.is_empty() && w.len() <= 48 && w.bytes().all(|b| b.is_ascii_alphabetic()) {
                            words.insert(w);
                            if words.len() >= MAX_LEARNED_WORDS {
                                return Self { words };
                            }
                        }
                    }
                }
            }
        }
        Self { words }
    }

    pub fn to_toml(&self) -> String {
        let mut out = String::from("# VNKR zero-cloud adaptive whitelist (auto-learned from double-Esc / 3x restore)\nwords = [\n");
        for w in &self.words {
            let _ = writeln!(out, "  {},", escape_toml_string(w));
        }
        out.push_str("]\n");
        out
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(content) = fs::read_to_string(path) else {
            return Self::default();
        };
        if content.len() > MAX_CONFIG_BYTES as usize {
            return Self::default();
        }
        // Support both single-line and multi-line `words = [ ... ]`.
        let collapsed = content.lines().map(strip_comment).collect::<Vec<_>>().join(" ");
        Self::from_toml(&collapsed)
    }

    pub fn add_word_and_save(path: &Path, word: &str) -> io::Result<bool> {
        let lower = word.trim().to_ascii_lowercase();
        if lower.is_empty() || lower.len() > 48 || !lower.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Ok(false);
        }
        let mut wl = Self::load_from(path);
        if wl.words.len() >= MAX_LEARNED_WORDS || !wl.words.insert(lower) {
            return Ok(false);
        }
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension(format!("toml.tmp.{}", std::process::id()));
        write_temp_file(&tmp, &wl.to_toml())?;
        if let Err(err) = fs::rename(&tmp, path) {
            let recovered = fs::remove_file(path).is_ok() && fs::rename(&tmp, path).is_ok();
            if !recovered {
                let _ = fs::remove_file(&tmp);
                return Err(err);
            }
        }
        Ok(true)
    }
}

pub struct LearnedWhitelistWatcher {
    path: PathBuf,
    last_modified: Option<SystemTime>,
}

impl LearnedWhitelistWatcher {
    pub fn new(path: PathBuf) -> Self {
        let last_modified = fs::metadata(&path).and_then(|meta| meta.modified()).ok();
        Self {
            path,
            last_modified,
        }
    }

    pub fn reload_if_changed(&mut self) -> Option<LearnedWhitelist> {
        let modified = fs::metadata(&self.path)
            .and_then(|meta| meta.modified())
            .ok()?;
        if self.last_modified == Some(modified) {
            return None;
        }
        self.last_modified = Some(modified);
        Some(LearnedWhitelist::load_from(&self.path))
    }
}
fn escape_toml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn parse_basic_string(input: &str) -> Option<(String, &str)> {
    let s = input.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, &s[i + 1..])),
            '\\' => {
                let (_, esc) = chars.next()?;
                match esc {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000C}'),
                    'u' | 'U' => {
                        let count = if esc == 'u' { 4 } else { 8 };
                        let mut hex = String::with_capacity(count);
                        for _ in 0..count {
                            let (_, hc) = chars.next()?;
                            hex.push(hc);
                        }
                        let code = u32::from_str_radix(&hex, 16).ok()?;
                        out.push(char::from_u32(code)?);
                    }
                    _ => return None,
                }
            }
            c => out.push(c),
        }
    }
    None
}

fn parse_literal_string(input: &str) -> Option<(String, &str)> {
    let s = input.strip_prefix('\'')?;
    let end = s.find('\'')?;
    Some((s[..end].to_string(), &s[end + 1..]))
}

fn clean_trailing(rest: &str) -> bool {
    let r = rest.trim_start();
    r.is_empty() || r.starts_with('#')
}
enum Value {
    Str(String),
    Bool(bool),
    Int(u64),
}

fn parse_value(raw: &str) -> Option<Value> {
    let raw = raw.trim_start();
    if raw.starts_with('"') {
        let (s, rest) = parse_basic_string(raw)?;
        if !clean_trailing(rest) {
            return None;
        }
        Some(Value::Str(s))
    } else if raw.starts_with('\'') {
        let (s, rest) = parse_literal_string(raw)?;
        if !clean_trailing(rest) {
            return None;
        }
        Some(Value::Str(s))
    } else {
        let token = raw.split('#').next()?.trim();
        match token {
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            t => t.parse::<u64>().ok().map(Value::Int),
        }
    }
}

fn parse_key(input: &str) -> Option<(String, &str)> {
    if input.starts_with('"') {
        parse_basic_string(input)
    } else if input.starts_with('\'') {
        parse_literal_string(input)
    } else {
        let idx = input.find('=')?;
        let key = input[..idx].trim_end();
        let valid = !key.is_empty()
            && key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.');
        if !valid {
            return None;
        }
        Some((key.to_string(), &input[idx..]))
    }
}

fn parse_key_value(line: &str) -> Option<(String, Value)> {
    let (key, rest) = parse_key(line)?;
    let rest = rest.trim_start().strip_prefix('=')?;
    let value = parse_value(rest.trim_start())?;
    Some((key, value))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Root,
    PerApp,
    PerSite,
    PerTitle,
    Macros,
    Unknown,
}

fn strip_comment(line: &str) -> &str {
    let mut in_basic = false;
    let mut in_literal = false;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        if in_basic {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_basic = false;
            }
        } else if in_literal {
            if c == '\'' {
                in_literal = false;
            }
        } else {
            match c {
                '"' => in_basic = true,
                '\'' => in_literal = true,
                '#' => return &line[..i],
                _ => {}
            }
        }
    }
    line
}
fn parse_section_header(line: &str) -> Option<Section> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?.trim();
    let name = if inner.starts_with('"') {
        let (name, rest) = parse_basic_string(inner)?;
        if !rest.trim().is_empty() {
            return None;
        }
        name
    } else if inner.starts_with('\'') {
        let (name, rest) = parse_literal_string(inner)?;
        if !rest.trim().is_empty() {
            return None;
        }
        name
    } else {
        if inner.is_empty()
            || !inner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
        {
            return None;
        }
        inner.to_string()
    };
    Some(match name.as_str() {
        "per_app" => Section::PerApp,
        "per_site" => Section::PerSite,
        "per_title" => Section::PerTitle,
        "macros" => Section::Macros,
        _ => Section::Unknown,
    })
}

fn set_bool(slot: &mut bool, value: Value) {
    if let Value::Bool(b) = value {
        *slot = b;
    }
}

fn lang_from(value: Value) -> Option<ConfigLang> {
    match value {
        Value::Str(s) => ConfigLang::parse(&s),
        _ => None,
    }
}

fn hotkey_from(value: Value) -> Option<ToggleHotkey> {
    match value {
        Value::Str(s) => ToggleHotkey::parse(&s),
        _ => None,
    }
}

fn input_method_from(value: Value) -> Option<InputMethod> {
    match value {
        Value::Str(s) => InputMethod::parse(&s),
        _ => None,
    }
}
fn apply_root(cfg: &mut AppConfig, key: &str, value: Value) {
    match key {
        "enabled" => set_bool(&mut cfg.enabled, value),
        "default_mode" => {
            if let Some(lang) = lang_from(value) {
                cfg.default_mode = lang;
            }
        }
        "input_method" => {
            if let Some(method) = input_method_from(value) {
                cfg.input_method = method;
            }
        }
        "auto_switch" => set_bool(&mut cfg.auto_switch, value),
        "modern_orthography" => set_bool(&mut cfg.modern_orthography, value),
        "spell_check" => set_bool(&mut cfg.spell_check, value),
        "restore_on_invalid" => set_bool(&mut cfg.restore_on_invalid, value),
        "typo_repair" => set_bool(&mut cfg.typo_repair, value),
        "teencode" => set_bool(&mut cfg.teencode, value),
        "w_to_u_horn" => set_bool(&mut cfg.w_to_u_horn, value),
        "auto_start" => set_bool(&mut cfg.auto_start, value),
        "diagnostic_log" => set_bool(&mut cfg.diagnostic_log, value),
        "show_underline" => set_bool(&mut cfg.show_underline, value),
        "auto_check_update" => set_bool(&mut cfg.auto_check_update, value),
        "smart_predict" => set_bool(&mut cfg.smart_predict, value),
        "proofread_hotkey" => {
            if let Value::Str(s) = value {
                if let Some(hk) = ProofreadHotkey::parse(&s) {
                    cfg.proofread_hotkey = hk;
                }
            }
        }
        "skipped_version" => {
            if let Value::Str(s) = value {
                cfg.skipped_version = s.trim().to_string();
            }
        }
        "pause_auto_secs" => {
            if let Value::Int(n) = value {
                cfg.pause_auto_secs = n;
            }
        }
        "toggle_hotkey" => {
            if let Some(hotkey) = hotkey_from(value) {
                cfg.toggle_hotkey = hotkey;
            }
        }
        _ => {}
    }
}

fn lookup_ci(map: &BTreeMap<String, ConfigLang>, key: &str) -> Option<ConfigLang> {
    if let Some(lang) = map.get(key) {
        return Some(*lang);
    }
    let needle = key.trim().to_lowercase();
    if needle.is_empty() {
        return None;
    }
    map.iter()
        .find(|(k, _)| k.to_lowercase() == needle)
        .map(|(_, lang)| *lang)
}

fn write_temp_file(path: &Path, contents: &str) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(contents.as_bytes())?;
    file.flush()?;
    file.sync_all()?;
    Ok(())
}
impl AppConfig {
    pub fn to_toml(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "enabled = {}", self.enabled);
        let _ = writeln!(
            out,
            "default_mode = {}",
            escape_toml_string(self.default_mode.as_str())
        );
        let _ = writeln!(
            out,
            "input_method = {}",
            escape_toml_string(self.input_method.as_str())
        );
        let _ = writeln!(out, "auto_switch = {}", self.auto_switch);
        let _ = writeln!(out, "pause_auto_secs = {}", self.pause_auto_secs);
        let _ = writeln!(out, "modern_orthography = {}", self.modern_orthography);
        let _ = writeln!(out, "spell_check = {}", self.spell_check);
        let _ = writeln!(out, "restore_on_invalid = {}", self.restore_on_invalid);
        let _ = writeln!(out, "typo_repair = {}", self.typo_repair);
        let _ = writeln!(out, "teencode = {}", self.teencode);
        let _ = writeln!(out, "w_to_u_horn = {}", self.w_to_u_horn);
        let _ = writeln!(
            out,
            "toggle_hotkey = {}",
            escape_toml_string(self.toggle_hotkey.as_str())
        );
        let _ = writeln!(out, "auto_start = {}", self.auto_start);
        let _ = writeln!(out, "diagnostic_log = {}", self.diagnostic_log);
        let _ = writeln!(out, "show_underline = {}", self.show_underline);
        let _ = writeln!(out, "auto_check_update = {}", self.auto_check_update);
        let _ = writeln!(out, "smart_predict = {}", self.smart_predict);
        let _ = writeln!(
            out,
            "proofread_hotkey = {}",
            escape_toml_string(self.proofread_hotkey.as_str())
        );
        let _ = writeln!(
            out,
            "skipped_version = {}",
            escape_toml_string(&self.skipped_version)
        );

        out.push_str("\n[per_app]\n");
        for (key, lang) in &self.per_app {
            let _ = writeln!(
                out,
                "{} = {}",
                escape_toml_string(key),
                escape_toml_string(lang.as_str())
            );
        }

        out.push_str("\n[per_site]\n");
        for (key, lang) in &self.per_site {
            let _ = writeln!(
                out,
                "{} = {}",
                escape_toml_string(key),
                escape_toml_string(lang.as_str())
            );
        }

        out.push_str("\n[per_title]\n");
        for (key, lang) in &self.per_title {
            let _ = writeln!(
                out,
                "{} = {}",
                escape_toml_string(key),
                escape_toml_string(lang.as_str())
            );
        }

        out.push_str("\n[macros]\n");
        for (key, value) in &self.macros {
            let _ = writeln!(
                out,
                "{} = {}",
                escape_toml_string(key),
                escape_toml_string(value)
            );
        }

        out
    }
    pub fn from_toml(input: &str) -> Self {
        let mut cfg = Self::default();
        let mut section = Section::Root;

        for raw_line in input.lines() {
            let line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') {
                section = parse_section_header(line).unwrap_or(Section::Unknown);
                continue;
            }
            let Some((key, value)) = parse_key_value(line) else {
                continue;
            };
            match section {
                Section::Root => apply_root(&mut cfg, &key, value),
                Section::PerApp => {
                    if let Some(lang) = lang_from(value) {
                        cfg.per_app.insert(key, lang);
                    }
                }
                Section::PerSite => {
                    if let Some(lang) = lang_from(value) {
                        cfg.per_site.insert(key, lang);
                    }
                }
                Section::PerTitle => {
                    if let Some(lang) = lang_from(value) {
                        cfg.per_title.insert(key, lang);
                    }
                }
                Section::Macros => {
                    if let Value::Str(text) = value {
                        cfg.macros.insert(key, text);
                    }
                }
                Section::Unknown => {}
            }
        }

        cfg
    }

    pub fn load_from(path: &Path) -> Self {
        let ok_size = fs::metadata(path)
            .map(|m| m.len() <= MAX_CONFIG_BYTES)
            .unwrap_or(false);
        if !ok_size {
            return Self::default();
        }
        match fs::read_to_string(path) {
            Ok(contents) => Self::from_toml(&contents),
            Err(_) => Self::default(),
        }
    }

    pub fn load_or_create_default() -> Self {
        let path = config_path();
        if path.exists() {
            return Self::load_from(&path);
        }
        let legacy = legacy_config_path();
        if legacy.is_file() {
            let cfg = Self::load_from(&legacy);
            let _ = cfg.save_to(&path);
            return cfg;
        }
        let cfg = Self::default();
        let _ = cfg.save_to(&path);
        cfg
    }
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        let contents = self.to_toml();
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
        if let Some(dir) = parent {
            fs::create_dir_all(dir)?;
        }

        let file_name = path.file_name().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "config path has no file name")
        })?;
        let mut tmp_name = OsString::from(".");
        tmp_name.push(file_name);
        tmp_name.push(format!(".tmp.{}", std::process::id()));
        let tmp_path = match parent {
            Some(dir) => dir.join(&tmp_name),
            None => PathBuf::from(&tmp_name),
        };

        if let Err(err) = write_temp_file(&tmp_path, &contents) {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }

        if let Err(err) = fs::rename(&tmp_path, path) {
            let recovered = fs::remove_file(path).is_ok() && fs::rename(&tmp_path, path).is_ok();
            if !recovered {
                let _ = fs::remove_file(&tmp_path);
                return Err(err);
            }
        }

        Ok(())
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&config_path())
    }

    pub fn resolve_mode_for(&self, app_exe: &str, site_host: Option<&str>) -> Option<ConfigLang> {
        self.resolve_mode_with_title(app_exe, site_host, None)
    }

    /// Resolve preferred language mode with precedence:
    /// `[per_site]` > `[per_title]` (case-insensitive substring) > `[per_app]` > built-in Remote Desktop guard.
    pub fn resolve_mode_with_title(
        &self,
        app_exe: &str,
        site_host: Option<&str>,
        window_title: Option<&str>,
    ) -> Option<ConfigLang> {
        if let Some(host) = site_host {
            if let Some(lang) = lookup_ci(&self.per_site, host) {
                return Some(lang);
            }
        }
        if let Some(title) = window_title {
            let title_lower = title.to_lowercase();
            if !title_lower.is_empty() {
                if let Some((_, lang)) = self
                    .per_title
                    .iter()
                    .find(|(k, _)| !k.trim().is_empty() && title_lower.contains(&k.trim().to_lowercase()))
                {
                    return Some(*lang);
                }
            }
        }
        if let Some(lang) = lookup_ci(&self.per_app, app_exe) {
            return Some(lang);
        }
        if is_remote_desktop_exe(app_exe) {
            return Some(ConfigLang::En);
        }
        None
    }
}
pub struct ConfigWatcher {
    path: PathBuf,
    last_modified: Option<SystemTime>,
}

impl ConfigWatcher {
    pub fn new(path: PathBuf) -> Self {
        let last_modified = fs::metadata(&path).and_then(|meta| meta.modified()).ok();
        Self {
            path,
            last_modified,
        }
    }

    pub fn reload_if_changed(&mut self) -> Option<AppConfig> {
        let modified = fs::metadata(&self.path)
            .and_then(|meta| meta.modified())
            .ok()?;
        if self.last_modified == Some(modified) {
            return None;
        }
        self.last_modified = Some(modified);
        Some(AppConfig::load_from(&self.path))
    }
}

static LOG_SEQ: AtomicU64 = AtomicU64::new(0);

pub struct DiagnosticLogger {
    log_path: PathBuf,
    enabled: bool,
}

impl DiagnosticLogger {
    pub fn new(log_path: PathBuf, enabled: bool) -> Self {
        Self { log_path, enabled }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
    pub fn log_event(
        &self,
        app: &str,
        is_password: bool,
        event: &str,
        latency_us: u64,
        detail: &str,
    ) {
        if !self.enabled || is_password {
            return;
        }

        if let Some(parent) = self.log_path.parent().filter(|p| !p.as_os_str().is_empty()) {
            let _ = fs::create_dir_all(parent);
        }

        self.rotate_if_needed();

        let line = Self::format_line(app, event, latency_us, detail);
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            let _ = file.write_all(line.as_bytes());
            let _ = file.flush();
        }
    }

    fn rotate_if_needed(&self) {
        let size = match fs::metadata(&self.log_path) {
            Ok(meta) => meta.len(),
            Err(_) => return,
        };
        if size <= MAX_LOG_BYTES {
            return;
        }
        let mut rotated = self.log_path.clone().into_os_string();
        rotated.push(".1");
        let rotated = PathBuf::from(rotated);
        let _ = fs::remove_file(&rotated);
        let _ = fs::rename(&self.log_path, &rotated);
    }

    fn format_line(app: &str, event: &str, latency_us: u64, detail: &str) -> String {
        let ts_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let seq = LOG_SEQ.fetch_add(1, Ordering::Relaxed);
        format!(
            "ts_unix_ms={} seq={} app={} event={} latency_us={} detail={}\n",
            ts_ms,
            seq,
            escape_toml_string(app),
            escape_toml_string(event),
            latency_us,
            escape_toml_string(detail)
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "viet-config-tests-{}-{}-{}",
                tag,
                std::process::id(),
                n
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn bump_mtime(path: &Path) {
        let file = OpenOptions::new()
            .write(true)
            .open(path)
            .expect("open for mtime bump");
        file.set_modified(SystemTime::now() + Duration::from_secs(5))
            .expect("set mtime");
    }
    #[test]
    fn config_version_matches_package() {
        assert_eq!(config_version(), env!("CARGO_PKG_VERSION"));
        assert_eq!(CONFIG_RELOAD_EVENT_NAME, "Local\\VNKR_ConfigReload");
    }

    #[test]
    fn show_underline_toml_round_trip() {
        let mut cfg = AppConfig::default();
        assert!(!cfg.show_underline);
        cfg.show_underline = true;
        let toml = cfg.to_toml();
        assert!(toml.contains("show_underline = true"));
        let parsed = AppConfig::from_toml(&toml);
        assert!(parsed.show_underline);
    }

    #[test]
    fn default_mode_defaults_to_vi_and_round_trips() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.default_mode, ConfigLang::Vi);
        let toml = cfg.to_toml();
        assert!(toml.contains("default_mode = \"Vi\""));
        assert_eq!(AppConfig::from_toml(&toml).default_mode, ConfigLang::Vi);
        assert_eq!(
            AppConfig::from_toml("default_mode = \"En\"").default_mode,
            ConfigLang::En
        );
        assert_eq!(AppConfig::from_toml("enabled = true").default_mode, ConfigLang::Vi);
    }

    #[test]
    fn proofread_hotkey_and_learned_whitelist_round_trip() {
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.proofread_hotkey, ProofreadHotkey::CtrlAltV);
        cfg.proofread_hotkey = ProofreadHotkey::AltShiftV;
        assert_eq!(
            AppConfig::from_toml(&cfg.to_toml()).proofread_hotkey,
            ProofreadHotkey::AltShiftV
        );

        let dir = TempDir::new("whitelist");
        let path = dir.path().join("learned_whitelist.toml");
        assert!(LearnedWhitelist::add_word_and_save(&path, "MyTerm").expect("save 1"));
        assert!(!LearnedWhitelist::add_word_and_save(&path, "myterm").expect("dedup"));
        assert!(LearnedWhitelist::add_word_and_save(&path, "vnkr").expect("save 2"));
        let loaded = LearnedWhitelist::load_from(&path);
        assert!(loaded.words.contains("myterm"));
        assert!(loaded.words.contains("vnkr"));
    }

    #[test]
    fn per_title_and_remote_desktop_precedence() {
        let mut cfg = AppConfig::default();
        cfg.per_app.insert("chrome.exe".to_string(), ConfigLang::Vi);
        cfg.per_title
            .insert("SSH Console".to_string(), ConfigLang::En);
        cfg.per_site.insert("docs.rs".to_string(), ConfigLang::Vi);

        // per_site overrides per_title
        assert_eq!(
            cfg.resolve_mode_with_title("chrome.exe", Some("docs.rs"), Some("SSH Console - Chrome")),
            Some(ConfigLang::Vi)
        );
        // per_title overrides per_app
        assert_eq!(
            cfg.resolve_mode_with_title("chrome.exe", None, Some("Prod SSH Console - Chrome")),
            Some(ConfigLang::En)
        );
        // per_app used when no site/title match
        assert_eq!(
            cfg.resolve_mode_with_title("chrome.exe", None, Some("Tin tức - Chrome")),
            Some(ConfigLang::Vi)
        );
        // Remote desktop defaults to En
        assert_eq!(
            cfg.resolve_mode_with_title("mstsc.exe", None, Some("Server 01")),
            Some(ConfigLang::En)
        );
        assert_eq!(
            cfg.resolve_mode_with_title("AnyDesk.exe", None, None),
            Some(ConfigLang::En)
        );
        // Regular unknown app returns None (caller uses cfg.default_mode = Vi)
        assert_eq!(
            cfg.resolve_mode_with_title("notepad.exe", None, Some("Untitled")),
            None
        );

        let parsed = AppConfig::from_toml(&cfg.to_toml());
        assert_eq!(
            parsed.per_title.get("SSH Console").copied(),
            Some(ConfigLang::En)
        );
    }

    #[test]
    fn auto_check_update_toml_round_trip() {
        let mut cfg = AppConfig::default();
        assert!(cfg.auto_check_update);
        cfg.auto_check_update = false;
        let toml = cfg.to_toml();
        assert!(toml.contains("auto_check_update = false"));
        let parsed = AppConfig::from_toml(&toml);
        assert!(!parsed.auto_check_update);
    }

    #[test]
    fn smart_predict_toml_round_trip() {
        let mut cfg = AppConfig::default();
        assert!(!cfg.smart_predict);
        cfg.smart_predict = true;
        let toml = cfg.to_toml();
        assert!(toml.contains("smart_predict = true"));
        let parsed = AppConfig::from_toml(&toml);
        assert!(parsed.smart_predict);
    }

    #[test]
    fn input_method_toml_round_trip() {
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.input_method, InputMethod::Telex);
        cfg.input_method = InputMethod::Vni;
        let toml = cfg.to_toml();
        assert!(toml.contains("input_method = \"Vni\""));
        let parsed = AppConfig::from_toml(&toml);
        assert_eq!(parsed.input_method, InputMethod::Vni);
    }

    #[test]
    fn oversized_config_returns_default() {
        let path = std::env::temp_dir().join("vnkr_test_oversized_config.toml");
        let _ = fs::remove_file(&path);
        let oversized = "enabled = false\n".repeat(20_000);
        assert!(oversized.len() as u64 > MAX_CONFIG_BYTES);
        fs::write(&path, oversized).expect("write oversized config");
        let loaded = AppConfig::load_from(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(loaded, AppConfig::default());
    }

    #[test]
    fn defaults_match_spec() {
        let cfg = AppConfig::default();
        assert!(cfg.enabled);
        assert!(cfg.auto_switch);
        assert_eq!(cfg.pause_auto_secs, 5);
        assert!(!cfg.modern_orthography);
        assert!(cfg.spell_check);
        assert!(cfg.restore_on_invalid);
        assert!(cfg.typo_repair);
        assert!(cfg.teencode);
        assert!(cfg.w_to_u_horn);
        assert_eq!(cfg.toggle_hotkey, ToggleHotkey::CtrlShift);
        assert!(cfg.auto_start);
        assert!(!cfg.diagnostic_log);
        assert!(!cfg.show_underline);
        assert!(cfg.auto_check_update);
        assert!(!cfg.smart_predict);
        assert!(cfg.per_app.is_empty());
        assert!(cfg.per_site.is_empty());
        assert!(cfg.macros.is_empty());
    }

    #[test]
    fn path_helpers_resolve_under_data_dir() {
        let dir = data_dir();
        assert!(dir.ends_with("VNKR"));
        assert_eq!(config_path(), dir.join("config.toml"));
        assert_eq!(debug_log_path(), dir.join("debug.log"));
    }

    #[test]
    fn enum_parsing_is_lenient() {
        assert_eq!(
            ToggleHotkey::parse("ctrl+shift"),
            Some(ToggleHotkey::CtrlShift)
        );
        assert_eq!(ToggleHotkey::parse(" AltZ "), Some(ToggleHotkey::AltZ));
        assert_eq!(ToggleHotkey::parse("alt`"), Some(ToggleHotkey::AltGrave));
        assert_eq!(
            ToggleHotkey::parse("altgrave"),
            Some(ToggleHotkey::AltGrave)
        );
        assert_eq!(ToggleHotkey::parse("nope"), None);
        assert_eq!(ConfigLang::parse("VI"), Some(ConfigLang::Vi));
        assert_eq!(ConfigLang::parse(" en "), Some(ConfigLang::En));
        assert_eq!(ConfigLang::parse("fr"), None);
    }
    #[test]
    fn toml_round_trip_preserves_unicode_and_special_chars() {
        let mut cfg = AppConfig {
            enabled: false,
            pause_auto_secs: 42,
            modern_orthography: true,
            toggle_hotkey: ToggleHotkey::AltGrave,
            ..AppConfig::default()
        };
        cfg.per_app.insert("code.exe".to_string(), ConfigLang::Vi);
        cfg.per_app.insert("Some App-1".to_string(), ConfigLang::En);
        cfg.per_site
            .insert("github.com".to_string(), ConfigLang::En);
        cfg.per_site.insert("tinhte.vn".to_string(), ConfigLang::Vi);
        cfg.macros.insert("vn".to_string(), "Việt Nam".to_string());
        cfg.macros.insert(
            "quote\"back\\slash".to_string(),
            "line1\nline2\tend\r".to_string(),
        );
        cfg.macros
            .insert("hòa thúy".to_string(), "dấu \"nặng\" \\ x".to_string());

        let toml = cfg.to_toml();
        assert!(toml.contains("Việt Nam"));
        assert!(toml.contains("\\n"));
        assert!(toml.contains("\\\""));
        assert!(toml.contains("[per_app]"));
        assert!(toml.contains("\"code.exe\" = \"Vi\""));

        let parsed = AppConfig::from_toml(&toml);
        assert_eq!(parsed, cfg);
    }
    #[test]
    fn from_toml_ignores_comments_and_unknown_keys() {
        let input = r#"
# leading comment
enabled = false # trailing comment
auto_switch = true
unknown_key = 123

[per_app]
"code.exe" = "Vi"   # inline comment
this line has no assignment
unquoted.bad = "En"

[unknown_section]
whatever = "x"

[macros]
vn = "Việt Nam"
'lit' = 'raw value'
"#;

        let cfg = AppConfig::from_toml(input);
        assert!(!cfg.enabled);
        assert!(cfg.auto_switch);
        assert_eq!(cfg.pause_auto_secs, 5);
        assert_eq!(cfg.per_app.get("code.exe"), Some(&ConfigLang::Vi));
        assert_eq!(cfg.per_app.get("unquoted.bad"), Some(&ConfigLang::En));
        assert_eq!(cfg.macros.get("vn").map(String::as_str), Some("Việt Nam"));
        assert_eq!(cfg.macros.get("lit").map(String::as_str), Some("raw value"));
    }
    #[test]
    fn from_toml_skips_malformed_lines_and_keeps_valid_fields() {
        let input = concat!(
            "enabled = false\n",
            "pause_auto_secs = not_a_number\n",
            "spell_check = \"yes\"\n",
            "toggle_hotkey = \"Nope\"\n",
            "teencode = false\n",
            "[per_app\n",
            "broken = \n",
            "\"code.exe\" = \"Vi\"\n"
        );

        let cfg = AppConfig::from_toml(input);
        assert!(!cfg.enabled);
        assert_eq!(cfg.pause_auto_secs, 5);
        assert!(cfg.spell_check);
        assert_eq!(cfg.toggle_hotkey, ToggleHotkey::CtrlShift);
        assert!(!cfg.teencode);
        assert!(cfg.per_app.is_empty());
    }

    #[test]
    fn from_toml_never_panics_on_garbage() {
        let inputs = [
            "",
            "]]]",
            "[",
            "= = =",
            "\"unterminated",
            "key = \"unterminated",
            "\u{0}\u{1}",
            "[per_app]\n\"a\" = \"zz\"\n",
            "[macros]\nx = 5\n",
        ];
        for input in inputs {
            let cfg = AppConfig::from_toml(input);
            assert_eq!(cfg, AppConfig::default());
        }
    }
    #[test]
    fn save_to_creates_dirs_and_overwrites_existing_file() {
        let dir = TempDir::new("save");
        let path = dir.path().join("nested").join("deeper").join("config.toml");

        let first = AppConfig {
            pause_auto_secs: 11,
            ..AppConfig::default()
        };
        first.save_to(&path).expect("first save");
        assert!(path.exists());
        assert_eq!(AppConfig::load_from(&path), first);

        let mut second = AppConfig {
            pause_auto_secs: 22,
            ..AppConfig::default()
        };
        second.macros.insert("vn".to_string(), "Việt".to_string());
        second.save_to(&path).expect("overwrite existing config");
        let loaded = AppConfig::load_from(&path);
        assert_eq!(loaded, second);
        assert_eq!(loaded.pause_auto_secs, 22);

        let leftovers: Vec<String> = fs::read_dir(path.parent().expect("parent dir"))
            .expect("read dir")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name.contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty(), "leftover temp files: {leftovers:?}");
    }

    #[test]
    fn load_from_missing_or_unreadable_returns_default() {
        let dir = TempDir::new("load");
        let missing = dir.path().join("nope.toml");
        assert_eq!(AppConfig::load_from(&missing), AppConfig::default());
        assert_eq!(AppConfig::load_from(dir.path()), AppConfig::default());
    }
    #[test]
    fn resolve_mode_for_prefers_site_and_is_case_insensitive() {
        let mut cfg = AppConfig::default();
        cfg.per_app.insert("Code.EXE".to_string(), ConfigLang::Vi);
        cfg.per_site
            .insert("GitHub.com".to_string(), ConfigLang::En);

        assert_eq!(cfg.resolve_mode_for("code.exe", None), Some(ConfigLang::Vi));
        assert_eq!(
            cfg.resolve_mode_for("CODE.EXE", Some("github.COM")),
            Some(ConfigLang::En)
        );
        assert_eq!(
            cfg.resolve_mode_for("code.exe", Some("example.org")),
            Some(ConfigLang::Vi)
        );
        assert_eq!(cfg.resolve_mode_for("notepad.exe", None), None);
        assert_eq!(
            cfg.resolve_mode_for("notepad.exe", Some("example.org")),
            None
        );
    }

    #[test]
    fn watcher_reports_only_after_change() {
        let dir = TempDir::new("watch");
        let path = dir.path().join("config.toml");

        let cfg = AppConfig {
            pause_auto_secs: 7,
            ..AppConfig::default()
        };
        cfg.save_to(&path).expect("save initial");

        let mut watcher = ConfigWatcher::new(path.clone());
        assert!(watcher.reload_if_changed().is_none());

        let changed = AppConfig {
            pause_auto_secs: 99,
            ..AppConfig::default()
        };
        changed.save_to(&path).expect("save changed");
        bump_mtime(&path);

        let reloaded = watcher.reload_if_changed().expect("config changed");
        assert_eq!(reloaded.pause_auto_secs, 99);
        assert!(watcher.reload_if_changed().is_none());
    }

    #[test]
    fn watcher_detects_newly_created_file() {
        let dir = TempDir::new("watch-new");
        let path = dir.path().join("config.toml");

        let mut watcher = ConfigWatcher::new(path.clone());
        assert!(watcher.reload_if_changed().is_none());

        AppConfig::default()
            .save_to(&path)
            .expect("save new config");
        assert!(watcher.reload_if_changed().is_some());
    }
    #[test]
    fn logger_disabled_touches_nothing() {
        let dir = TempDir::new("log-off");
        let path = dir.path().join("debug.log");

        let mut logger = DiagnosticLogger::new(path.clone(), false);
        assert!(!logger.is_enabled());
        logger.log_event("code.exe", false, "keydown", 120, "detail");
        assert!(!path.exists());

        logger.set_enabled(true);
        assert!(logger.is_enabled());
        logger.log_event("code.exe", false, "keydown", 120, "detail");
        assert!(path.exists());
    }

    #[test]
    fn logger_skips_password_context() {
        let dir = TempDir::new("log-pw");
        let path = dir.path().join("debug.log");

        let logger = DiagnosticLogger::new(path.clone(), true);
        logger.log_event("keepass.exe", true, "keydown", 10, "secret");
        assert!(!path.exists());
    }

    #[test]
    fn logger_appends_single_structured_lines() {
        let dir = TempDir::new("log-append");
        let path = dir.path().join("debug.log");

        let logger = DiagnosticLogger::new(path.clone(), true);
        logger.log_event("code.exe", false, "key \"down\"", 120, "dòng 1\ndòng 2");
        logger.log_event("code.exe", false, "commit", 0, "");

        let content = fs::read_to_string(&path).expect("read log");
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("app=\"code.exe\""));
        assert!(lines[0].contains("latency_us=120"));
        assert!(lines[0].contains("key \\\"down\\\""));
        assert!(lines[0].contains("dòng 1\\ndòng 2"));
        assert!(lines[1].contains("event=\"commit\""));
    }
    #[test]
    fn logger_rotates_when_over_limit() {
        let dir = TempDir::new("log-rotate");
        let path = dir.path().join("debug.log");
        let rotated = dir.path().join("debug.log.1");
        let oversize = (MAX_LOG_BYTES as usize) + 10;

        fs::write(&path, vec![b'x'; oversize]).expect("seed oversize log");
        let logger = DiagnosticLogger::new(path.clone(), true);
        logger.log_event("code.exe", false, "keydown", 1, "after rotation");

        assert!(rotated.exists());
        assert_eq!(
            fs::metadata(&rotated).expect("rotated meta").len(),
            oversize as u64
        );
        let fresh = fs::read_to_string(&path).expect("read fresh log");
        assert!(fresh.contains("after rotation"));
        assert!(fresh.len() < 1024);

        fs::write(&path, vec![b'y'; oversize]).expect("seed second oversize log");
        logger.log_event("code.exe", false, "keydown", 2, "second rotation");
        let rotated_content = fs::read_to_string(&rotated).expect("read rotated log");
        assert!(rotated_content.starts_with('y'));
        assert!(fs::read_to_string(&path)
            .expect("read fresh log again")
            .contains("second rotation"));
    }

    #[test]
    fn logger_does_not_rotate_at_or_below_limit() {
        let dir = TempDir::new("log-norotate");
        let path = dir.path().join("debug.log");
        let rotated = dir.path().join("debug.log.1");

        fs::write(&path, vec![b'x'; MAX_LOG_BYTES as usize]).expect("seed exact-size log");
        let logger = DiagnosticLogger::new(path.clone(), true);
        logger.log_event("code.exe", false, "keydown", 3, "no rotation");

        assert!(!rotated.exists());
        assert!(fs::metadata(&path).expect("log meta").len() > MAX_LOG_BYTES);
    }

    #[test]
    fn skipped_version_toml_round_trip() {
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.skipped_version, "");
        cfg.skipped_version = "1.7.2".to_string();

        let toml = cfg.to_toml();
        let parsed = AppConfig::from_toml(&toml);
        assert_eq!(parsed.skipped_version, "1.7.2");
    }
}
