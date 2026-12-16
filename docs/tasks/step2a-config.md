# Task 2A: Implement `crates/viet-config` for VietRustIME

> **Note on existing draft:** `crates/viet-config/src/lib.rs` currently contains a partial 246-line draft from an earlier interrupted run. Inspect it, clean any incomplete functions or non-ASCII artifacts, complete all remaining requirements & unit tests, self-review, and verify with `cargo test` and `cargo clippy`.

## Context & Strict Scope
- Repository root: `D:\AI\Antigravity\workspaces\VietRustIME`
- Toolchain activation in PowerShell before ANY `cargo` command:
  ```powershell
  . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
  ```
- **ONLY modify files inside `crates/viet-config/**`.**
- Keep **zero external crate dependencies** in `crates/viet-config/Cargo.toml` (pure `std` Rust only) so `viet_tsf.dll` stays tiny and fast to compile.
- Do NOT touch `crates/viet-engine`, `crates/viet-tsf`, `crates/viet-tray`, `Cargo.toml`, or `.cargo/**`.

## Exact Requirements for `crates/viet-config`
Keep `pub fn config_version() -> &'static str` and implement:
1. **Types:**
   - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ConfigLang { Vi, En }`
   - `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ToggleHotkey { CtrlShift, AltZ, AltGrave }`
   - `#[derive(Debug, Clone, PartialEq, Eq)] pub struct AppConfig` with fields:
     - `pub enabled: bool` (`true`)
     - `pub auto_switch: bool` (`true`)
     - `pub pause_auto_secs: u64` (`5`)
     - `pub modern_orthography: bool` (`false` — old style `hòa, thúy`)
     - `pub spell_check: bool` (`true`)
     - `pub restore_on_invalid: bool` (`true`)
     - `pub typo_repair: bool` (`true`)
     - `pub teencode: bool` (`true`)
     - `pub toggle_hotkey: ToggleHotkey` (`CtrlShift`)
     - `pub auto_start: bool` (`true`)
     - `pub diagnostic_log: bool` (`false`)
     - `pub per_app: BTreeMap<String, ConfigLang>` (empty)
     - `pub per_site: BTreeMap<String, ConfigLang>` (empty)
     - `pub macros: BTreeMap<String, String>` (empty)
     Implement `Default` with those defaults.

2. **Path Helpers & Constants:**
   - `pub const CONFIG_RELOAD_EVENT_NAME: &str = "Local\\VietRustIME_ConfigReload";`
   - `pub fn data_dir() -> PathBuf` — uses `LOCALAPPDATA` env var + `"VietRustIME"`, falling back safely to `std::env::temp_dir().join("VietRustIME")`.
   - `pub fn config_path() -> PathBuf` — `data_dir().join("config.toml")`
   - `pub fn debug_log_path() -> PathBuf` — `data_dir().join("debug.log")`

3. **Clean Hand-Written TOML Serializer & Parser + Atomic Persistence:**
   - `AppConfig::to_toml(&self) -> String` and `AppConfig::from_toml(input: &str) -> Self`
     - Handle `[per_app]`, `[per_site]`, `[macros]` sections cleanly.
     - Properly escape & unescape strings (`\"`, `\\`, `\n`, `\r`, `\t`), Vietnamese UTF-8 characters, keys with dots/hyphens/spaces (quoted TOML keys like `"code.exe"` or `"github.com"`).
     - Ignore unknown keys/sections and comments (`# ...`); if a line or field is malformed, skip only that line and preserve valid fields + defaults (never panic).
   - `AppConfig::load_from(path: &Path) -> Self` (returns `Default` on missing/unreadable file)
   - `AppConfig::load_or_create_default() -> Self`
   - `AppConfig::save_to(&self, path: &Path) -> std::io::Result<()>`
     - Creates parent directories if missing.
     - Atomic write: write to temp file in the same directory (e.g. `.config.toml.tmp.<pid>`), flush/sync, then replace target (`std::fs::rename`, handling Windows existing-target replacement cleanly if needed by removing target or retrying safely — actually on Windows `std::fs::rename` uses `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING` in modern Rust std, still test overwriting an existing file explicitly!).
   - `AppConfig::save(&self) -> std::io::Result<()>`
   - `AppConfig::resolve_mode_for(&self, app_exe: &str, site_host: Option<&str>) -> Option<ConfigLang>`:
     - Site takes precedence over app if present; case-insensitive lookup.
   - `pub struct ConfigWatcher` tracking `path: PathBuf` and `last_modified: Option<SystemTime>`, with `new(path: PathBuf)` and `reload_if_changed(&mut self) -> Option<AppConfig>`.

4. **DiagnosticLogger:**
   - `pub struct DiagnosticLogger`
   - `pub fn new(log_path: PathBuf, enabled: bool) -> Self`
   - `pub fn is_enabled(&self) -> bool`
   - `pub fn set_enabled(&mut self, enabled: bool)`
   - `pub fn log_event(&self, app: &str, is_password: bool, event: &str, latency_us: u64, detail: &str)`:
     - Immediately returns without touching disk if `!self.enabled` or `is_password`.
     - If file size exceeds `1_048_576` bytes (1 MB), rotates `debug.log` -> `debug.log.1` (replacing old `.1`).
     - Appends single structured UTF-8 line. Never panics on I/O errors.

5. **Unit Tests & Self-Review:**
   - Comprehensive unit tests covering: defaults, TOML round-trip with Unicode/special chars (`"`, `\`, `\n`, dots in `per_app`/`per_site`, Vietnamese macros), partial corrupt TOML fallback, atomic overwrite on existing file, `ConfigWatcher` change detection, `resolve_mode_for` precedence & case-insensitivity, `DiagnosticLogger` disabled/password skip/rotation.
   - Self-review your implementation once and run:
     ```powershell
     . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
     cargo test -p viet-config
     cargo clippy -p viet-config --all-targets -- -D warnings
     ```

## Handoff Format
Return compact JSON with STATUS (`VERIFIED` or `FAILED`), SUMMARY, FACTS, EVIDENCE, RESULT, ARTIFACTS, RISKS, UNCERTAINTIES, NEXT_ACTION_IF_FAILED.
