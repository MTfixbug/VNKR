# Task: Implement `viet-engine` and `viet-config` for VietRustIME (Step 2)

## Context & Workspace
- Repository root: `D:\AI\Antigravity\workspaces\VietRustIME`
- Read `docs/SPEC.md` first for full product philosophy and architecture.
- Toolchain activation in PowerShell before ANY `cargo` command:
  ```powershell
  . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
  ```
- **STRICT WRITABLE SCOPE:**
  - ONLY create or modify files under `crates/viet-engine/**` and `crates/viet-config/**`.
  - Do NOT modify `crates/viet-tsf/**`, `crates/viet-tray/**`, `assets/**`, `docs/SPEC.md`, `Cargo.toml`, or `.cargo/**` (keep zero external crate dependencies in `viet-engine` and `viet-config` so `viet_tsf.dll` stays tiny, fast to compile, and free of extra dependencies).

## Open-Source Reference Study (Mandatory First Step)
Before designing the implementation, inspect public rules, edge cases, and design decisions from top high-star open-source Vietnamese IMEs (using `curl.exe` / PowerShell `Invoke-RestMethod` on GitHub if helpful, or inspecting their documented rules):
- `khaphanspace/gonhanh.org` (Rust engine, English restoration & free-order Telex)
- `BambooEngine/bamboo-core` / `BambooEngine/ibus-bamboo` (1.5k+ stars, rigorous Vietnamese syllable/phonology FSM & spell rules)
- `tuyenvm/OpenKey` (987 stars, C++ Telex & quick-telex & spelling rules)
- `tonyminibot/Vikey` (`DECISIONS.md` and `Engine/` — context-aware EN/VI auto-switch, programming-aware rules, undo)

Synthesize the strongest proven mechanisms from those engines into clean, idiomatic, high-performance Rust.

---

## Part A: `crates/viet-engine` Requirements

1. **Safety & Performance:**
   - Must keep `#![forbid(unsafe_code)]`.
   - Must NEVER panic on any input (`char`, ASCII, non-ASCII Unicode, control chars, repeated backspaces, empty buffer, very long tokens > 256 chars).
   - Target latency: **< 1 ms per keystroke** (aim for **< 50 µs** average with zero large heap allocations on the hot path; use compact static tables/slices).

2. **Public API Contract (exact types & methods):**
   Keep `engine_version() -> &'static str` as well, and expose:
   ```rust
   #[derive(Debug, Clone, Copy, PartialEq, Eq)]
   pub enum LangMode {
       Vi,
       En,
   }

   #[derive(Debug, Clone, PartialEq, Eq)]
   pub struct EngineConfig {
       pub enabled: bool,
       pub modern_orthography: bool, // false = old style (hòa, thúy), true = new style (hoà, thuý)
       pub spell_check: bool,        // true
       pub restore_on_invalid: bool, // true
       pub auto_switch: bool,        // true
       pub typo_repair: bool,        // true
       pub teencode: bool,           // true
       pub macros: BTreeMap<String, String>,
   }
   // Implement Default matching the comments above (enabled: true).

   #[derive(Debug, Clone, Copy, PartialEq, Eq)]
   pub enum CommitReason {
       Normal,
       AutoSwitchToEn,
       AutoSwitchToVi,
       TypoRepaired,
       RestoredInvalid,
       ItShield,
       MacroExpanded,
       ManualEscape,
   }

   #[derive(Debug, Clone, Copy, PartialEq, Eq)]
   pub enum WordState {
       Empty,
       ComposingVi,
       RawPassThrough,
       ItProtected,
   }

   #[derive(Debug, Clone, PartialEq, Eq)]
   pub enum KeyAction {
       /// Let host app handle the key normally (used when disabled, or non-word char without pending rewrite).
       PassThrough,
       /// Replace active composition string with `text`. `raw` is the raw typed ASCII sequence.
       UpdateComposition {
           text: String,
           raw: String,
           state: WordState,
       },
       /// Commit word (plus optional trailing boundary char already appended or handled by caller; be crystal clear and consistent — see spec below).
       Commit {
           text: String,
           switch_mode: Option<LangMode>,
           reason: CommitReason,
       },
       /// Undo the immediately preceding auto-switch / typo repair / macro expansion on Backspace.
       UndoLast {
           replace_len_utf16: usize,
           replacement: String,
           restored_mode: Option<LangMode>,
       },
   }
   ```
   And `pub struct TelexEngine` with methods:
   - `pub fn new(config: EngineConfig) -> Self`
   - `pub fn config(&self) -> &EngineConfig`
   - `pub fn set_config(&mut self, config: EngineConfig)`
   - `pub fn mode(&self) -> LangMode`
   - `pub fn set_mode(&mut self, mode: LangMode)`
   - `pub fn set_manual_mode(&mut self, mode: LangMode, now_ms: u64)` (sets mode AND starts a 5000 ms pause on auto-switching)
   - `pub fn is_auto_switch_paused(&self, now_ms: u64) -> bool`
   - `pub fn process_char(&mut self, ch: char, now_ms: u64) -> KeyAction`
   - `pub fn process_backspace(&mut self) -> KeyAction`
   - `pub fn commit_boundary(&mut self, boundary: Option<char>, now_ms: u64) -> KeyAction`
   - `pub fn escape_restore(&mut self) -> KeyAction`
   - `pub fn reset(&mut self)`
   - `pub fn current_raw(&self) -> &str`
   - `pub fn current_text(&self) -> String`

   **Clarification on `commit_boundary(boundary, now_ms)` & `process_char` on boundary chars:**
   - If `process_char` receives a word-boundary character (like `' '`, `','`, `'.'`, `'!'`, `'?'`, `';'`, `':'`, `'\n'`, `'\t'`, `'('`, `')'`, etc.):
     - IMPORTANT for IT/Code tokens: `.` / `/` / `\` / `-` / `_` / `:` inside a token (e.g. `obj.dir`, `v1.0.31`, `192.168.1.1`, `C:\Users\Phuc`, `/home/phuc/ai`, `https://github.com/test`, `snake_case`, `kebab-case`, `my_var`) MUST NOT break the word into Vietnamese or strip IT-Shield protection! Think carefully about how `process_char` treats `_`, `.`, `/`, `\`, `-`, `:` when attached to an active token vs trailing sentence punctuation.
     - When `commit_boundary(boundary, now_ms)` is called (or when `process_char` encounters a true delimiter like space/newline/tab):
       - If there was an active composition/raw buffer that needs transformation (e.g. restore invalid to raw, auto-switch EN/VI, typo repair, macro expansion), return `KeyAction::Commit { text, switch_mode, reason }` where `text` is the final word (with `boundary` appended if `boundary.is_some()` and `text` replaces the composition + boundary, OR document and test cleanly!).
       - Let's lock this exact convention so `viet-tsf` and tests agree 100%:
         - In `KeyAction::Commit { text, switch_mode, reason }`: `text` is the **committed word ONLY** (WITHOUT the trailing boundary char unless the boundary char was part of the token). Wait: what if `process_char(' ', now_ms)` is called? If `process_char(' ', ...)` calls `commit_boundary(None, now_ms)` or `commit_boundary(Some(' '), now_ms)`:
         - Let's define: **`commit_boundary(boundary: Option<char>, now_ms: u64)` returns `Commit { text, .. }` where `text` includes `boundary` appended at the end if `boundary` is `Some(c)` (e.g., `Commit { text: "trường ".into(), ... }` or if `boundary` is `None` e.g. `commit_boundary(None, now)` then `text` is `"trường"`).** And if the buffer was empty on `commit_boundary(Some(_), _)`, return `PassThrough`. That way a caller feeding `"truongwf "` to `process_char` can reconstruct the exact output stream by replacing composition with `text` on `UpdateComposition` / `Commit` (plus `PassThrough` chars appended directly)! Let's verify: if `Commit { text, .. }` on `process_char(' ')` returns `"trường "`, then replacing the current composition with `"trường "` leaves `"trường "` in the document cleanly in ONE TSF edit session! And if the buffer was empty (`""`), `process_char(' ')` returns `PassThrough`, so TSF lets Windows type `' '` normally! Same for `UndoLast`: `replace_len_utf16` counts UTF-16 code units right before the cursor (including the trailing space if any, so Backspace right after `"more "` where `"more "` was auto-switched or `"thàn "` was repaired can restore the exact raw text + boundary, or if the user already deleted the space? Wait: when user types `"miếgn "` -> Commit `"miếng "`, cursor is after `" "`. Pressing Backspace immediately triggers `UndoLast` replacing `"miếng "` (6 UTF-16 units) with `"miếgn "` or `"miếgn"`? Usually pressing Backspace deletes the space or undoes the auto-change — let's make `UndoLast` replace `"miếng "` (6 UTF-16 units) with `"miếgn "` (or `"miếgn"` if `UndoLast` is triggered right after commit without space, wait: if `UndoLast` replaces `"miếng "` with `"miếgn "` and restores mode, user immediately gets `"miếgn "` back!). Document this clearly in `lib.rs` doc comments and test it thoroughly!

3. **Telex Rules (Telex-only, NO VNI):**
   - **Free-order modifiers and tones:** Users typing fast often press `w`, `a/e/o`, or tone keys (`s/f/r/x/j`) late or out of order:
     - `truongwf` -> `trường`, `truowngf` -> `trường`, `truowfng` -> `trường`, `truwowngf` -> `trường`
     - `tuongwr` -> `tưởng`, `chuwngf` -> `chừng`, `chungwf` -> `chừng`
     - `nuocws` -> `nước`, `dduocwj` -> `được`, `nguoiwf` -> `người`, `nguoifw` -> `người`
     - `cuoiws` -> `cưới`, `muonws` -> `muốn`, `quyenrf` -> `quyền`, `giuongwf` -> `giường`, `thuyefn` -> `thuyền`
     - `hoacwj` -> `hoặc`, `xoanws` -> `xoắn`, `ngoacwj` -> `ngoặc`
     - Handle `uw` + `ow` -> `ươ` (`truwowngf` -> `trường`), and `uow` + trailing `w` (`truongw` -> `trương`, `nuocw` -> `nước` when tone added). Wait: what about `huow` vs `thuow`? In `tuongw` -> `tương`, `duongwf` -> `đường`, `buonwf` -> `buồn`? Wait: `buonwf`! "buồn" is `buoonf` (`uo` has circumflex `uô`, not horn `ươ`! Wait: `buonf` without `w` or `buoonf` -> `buồn`, whereas `buonwf` has `w` which means `ươ`? No, `buồn` is `buoonf`! In Vietnamese, `ươ` is used in `trường, nước, được, người, tường, hưởng, sướng, mượn, rượu`, while `uô` is `buồn, muốn, luôn, xuống, cuộc`. Wait: in `muonws` -> `mướn` vs `muốn`! Let's be super careful: `m-u-o-n-s` = `muốn`? No, `muoons` = `muốn`, `muonws` = `mướn` (both are valid Vietnamese words: `mướn` = hire, `muốn` = want!). Be careful NOT to confuse `w` (horn `ư/ơ/ă`) with `o` (circumflex `ô`)! `muonws` has `w` so it MUST be `mướn`, whereas `muoons` has `oo` so it is `muốn`!).
   - **Tone placement:**
     - Old orthography (`modern_orthography = false`, DEFAULT): `hoaf` -> `hòa`, `thuys` -> `thúy`, `khoef` -> `khỏe`, `toanf` -> `toàn`, `loanf` -> `loàn`, `quyf` -> `quỳ`, `tuys` -> `túy`.
     - New orthography (`modern_orthography = true`): `hoaf` -> `hoà`, `thuys` -> `thuý`, `khoef` -> `khoẻ`.
     - `qu` and `gi` rules: `qu` keeps `u` as part of onset (`quar` -> `quả`, `quas` -> `quá`, `quaanf` -> `quần`, `quef` -> `què`, `quyf` -> `quỳ`). `gi` keeps `i` as onset when followed by another vowel (`giaf` -> `già`, `giowif` -> `giời`, `gioif` -> `giòi`, `giuongwf` -> `giường`), and uses `i` as vowel when alone or with coda (`gif` -> `gì`, `giws` -> invalid/not `gís`, `ginf` -> `gìn`).
   - **Capitalization preservation:**
     - `Truongwf` -> `Trường`, `TRUONGWF` -> `TRƯỜNG`, `DDuocwj` -> `Được` (or `ĐƯỢC` if all uppercase `DDUOCWJ` -> `ĐƯỢC`, `TruongWf` -> `Trường` keeping first-char case or per-letter case cleanly).
   - **Double-key escape / undo:**
     - `aaa` -> `aa`, `eee` -> `ee`, `ooo` -> `oo`, `ddd` -> `dd`, `www` -> `ww`, `ass` -> `as`, `caff` -> `caf`, `aww` -> `aw`, `z` removes tone (`trường` + `z` -> `trương`).

4. **Mức 2 Fast-Typing Typo & Transposition Repair:**
   - When `typo_repair == true` and in `Vi` mode:
     - Repair final digraph transpositions `gn` -> `ng`, `hn` -> `nh`, `hc` -> `ch` when the resulting word is a valid Vietnamese syllable AND the typed word either already has a Vietnamese diacritic/tone OR clearly represents a transposed Vietnamese syllable (`miếgn` / `mieesgn` -> `miếng`, `tiếgn` -> `tiếng`, `trườgn` -> `trường`, `đườgn` -> `đường`, `hướgn` -> `hướng`, `khôgn` -> `không`, `côgn` -> `công`, `cũgn` -> `cũng`, `nhưgn` -> `nhưng`, `thàhn` -> `thành`, `tìhn` -> `tình`, `chíhn` -> `chính`, `bệhn` -> `bệnh`, `sạhc` / `sahcj` -> `sạch`, `đọhc` -> `đọc`? Wait: `đọhc` is `đọc`? No, `hc` -> `ch`, e.g. `sạhc` -> `sạch`, `cáhc` -> `cách`, `mạhc` -> `mạch`, `thíhc` -> `thích`).
     - NEVER corrupt valid English words ending in `gn`/`hn`/`ch` (`sign`, `align`, `design`, `assign`, `resign`, `benign`, `foreign`, `john`, `cohn`, `tech`, `such`, `much`, `rich`, `which`, `watch`, `switch`, `branch`). Notice English `sign`/`align`/`design` have no Vietnamese tone/circumflex/horn/breve, and `tech`/`switch`/`branch` already end in `ch` (NOT `hc`)!

5. **Vietnamese Phonology Validator + IT/Code Shield + Smart Auto-Switch:**
   - Strict Vietnamese syllable validator:
     - Onsets: `""`, `b, c, ch, d, đ, g, gh, gi, h, k, kh, l, m, n, ng, ngh, nh, p, ph, qu, r, s, t, th, tr, v, x` (plus optional teencode `z`, `dz` when `teencode == true`).
     - Orthography rules: `k/gh/ngh` before `i, e, ê` (and `y` for `k` like `kỳ`, `ký`); `c/g/ng` NOT before `i, e, ê` (except rare foreign/loan if needed, keep standard strict).
     - Valid vowel nuclei (diphthongs/triphthongs) + valid codas (`""`, `c, ch, m, n, ng, nh, p, t`) + coda restrictions (e.g., `ch/nh` only after `a, ê, i`; `i/y` vs `u/o` semivowels).
     - Stop-coda tone rule: syllables ending in `c, ch, p, t` can ONLY carry `sắc` or `nặng` (never flat/huyền/hỏi/ngã).
   - **IT / Code Shield:**
     - Any token containing `_` (`snake_case`, `my_var`), internal uppercase (`camelCase`, `PascalCase`, `GitStatus`), digits (`v1.0.31`, `win11`, `x64`, `192.168.1.1`), path/URL chars (`/`, `\`, `:`, `@`, `=`, `+`, `*`, `<`, `>`, `|`, `~`), or internal `.` / `-` (`obj.dir`, `kebab-case`, `config.toml`) immediately switches the active token to `WordState::ItProtected` and restores raw ASCII if any Telex transformation had started!
     - Built-in static keyword shield (case-insensitive) for common CLI/dev/infra terms (`git`, `docker`, `kubectl`, `ssh`, `sudo`, `pwsh`, `powershell`, `cargo`, `rustc`, `rustup`, `python`, `pip`, `npm`, `node`, `const`, `var`, `let`, `fn`, `pub`, `impl`, `struct`, `enum`, `async`, `await`, `server`, `firewall`, `software`, `browser`, `windows`, `linux`, `ubuntu`, `proxmox`, `vmware`, `cisco`, `fortinet`, `router`, `switch`, `vlan`, `subnet`, `config`, `status`, `commit`, `branch`, `merge`, `build`, `script`, `admin`, `network`, `storage`, `backup`, `restore`, `cluster`, `nginx`, `redis`, `postgres`, `json`, `yaml`, `toml`, `http`, `https`, `localhost`, `ping`, `curl`, `grep`, `tmux`, `vim`, `nvim`, `bash`, `zsh`, `wsl`, `winget`, `choco`).
   - **Smart Auto-Switch EN ↔ VI:**
     - When `auto_switch == true` and NOT paused (`now_ms >= pause_until_ms`):
       - **VI → EN:** If word in `Vi` mode is invalid Vietnamese OR matches English lexicon / English cluster (`str, pr, fr, pl, cl, fl, br, dr, gr, cr, sp, st, sk, sw, bl, gl, sl, sh, wh` or `f/j/w/z` not acting as teencode), restore raw ASCII and emit `Commit { text: raw_with_boundary, switch_mode: Some(LangMode::En), reason: CommitReason::AutoSwitchToEn }` (WAIT: what if user types ONE English/IT word inside a Vietnamese sentence, like `"check lai server"`? Notice if `server` switches `mode` permanently to `En`, then the NEXT word `"giup"` might be typed in `En` mode unless `En -> Vi` auto-switch catches `"giup"` or `"giups"`! Think carefully:
         - For IT/code keywords/tokens (`server`, `firewall`, `git`, `snake_case`, `obj.dir`), if the user is in `Vi` mode, should IT Shield restore the word to raw ASCII WITHOUT permanently switching `mode` to `En` (or only switch `mode` to `En` on general English prose words like `this`, `makes`, `sense`, `more`, `hello`, `sorry`, `thanks`, OR let EN→VI auto-switch bring it back when Vietnamese Telex like `giups`, `xin chafo`, `truongwf` is typed)?
         - YES! Look how smart that is:
           1. `ItProtected` tokens (`git`, `server`, `firewall`, `snake_case`, `obj.dir`, `C:\...`) return `CommitReason::ItShield` with `switch_mode: None` (keeps user's `Vi` mode so the rest of their Vietnamese sentence `"check lai server proxmox giup minh"` works smoothly!).
           2. Non-IT English words when `auto_switch == true` (`more`, `this`, `makes`, `sense`, `hello`, `world`, `work`, `test`, `update`, etc.) restore raw ASCII and switch `Some(LangMode::En)` (`CommitReason::AutoSwitchToEn`)!
           3. When in `En` mode and `auto_switch == true`, typing an unmistakable Vietnamese Telex word (e.g. `chafo`->`chào`, `truongwf`->`trường`, `duocwj`->`được`, `khoong`->`không`, `tieengs`->`tiếng`, `vieetj`->`việt`, `giups`->`giúp`, `nhuwng`->`nhưng`, `nhieefu`->`nhiều`) auto-switches to `Some(LangMode::Vi)` (`CommitReason::AutoSwitchToVi`)!
           4. Note on ambiguous words like `to`, `on`, `in`, `no`, `an`, `me`, `do`, `go`, `so`, `we`, `he`, `at`, `is`, `it`, `my`, `by`, `or`, `as`, `of`, `if`, `up`, `us` — these are valid ASCII words in BOTH English and Vietnamese (without diacritics). NEVER switch modes on ambiguous short words alone; wait until a word clearly belongs to EN or VI (just like Vikey's `DECISIONS.md` rule!).
       - Make sure `AutoSwitch` handles `more` -> stays `more` (not `moẻ` or `mơ`), `this` -> `this`, `makes` -> `makes`, `sense` -> `sense`, `hello` -> `hello`, `check` -> `check`!
   - **Teencode:**
     - When `teencode == true`, allow `zui`, `zẻ`, `zậy`, `dzô`, `gòy`, `thík`, `bís`/`bíe`, `đc`, `k`, `ko`, `dc` without corrupting English words `zero`, `zone`, `zoom`, `look`, `book`, `zoo`.
   - **Macro Expansion:**
     - On word boundary commit, if `raw` (or case-matched key in `config.macros`) matches a configured macro, expand to the macro value with `CommitReason::MacroExpanded`. Support Undo via `Backspace`.

---

## Part B: `crates/viet-config` Requirements

1. **Zero external dependencies** (pure Rust `std` only — write a clean, rock-solid TOML parser & writer with proper string escaping and comment/section support).
2. **Public types & functions:**
   - `ConfigLang` (`Vi`, `En`)
   - `ToggleHotkey` (`CtrlShift`, `AltZ`, `AltGrave`)
   - `AppConfig` with fields:
     - `enabled: bool` (default `true`)
     - `auto_switch: bool` (default `true`)
     - `pause_auto_secs: u64` (default `5`)
     - `modern_orthography: bool` (default `false` — old style `hòa, thúy`)
     - `spell_check: bool` (default `true`)
     - `restore_on_invalid: bool` (default `true`)
     - `typo_repair: bool` (default `true`)
     - `teencode: bool` (default `true`)
     - `toggle_hotkey: ToggleHotkey` (default `CtrlShift`)
     - `auto_start: bool` (default `true`)
     - `diagnostic_log: bool` (default `false`)
     - `per_app: BTreeMap<String, ConfigLang>`
     - `per_site: BTreeMap<String, ConfigLang>`
     - `macros: BTreeMap<String, String>`
   - Path helpers:
     - `pub const CONFIG_RELOAD_EVENT_NAME: &str = "Local\\VietRustIME_ConfigReload";`
     - `pub fn data_dir() -> PathBuf` (uses `%LOCALAPPDATA%\VietRustIME`, with safe fallback)
     - `pub fn config_path() -> PathBuf`
     - `pub fn debug_log_path() -> PathBuf`
   - Persistence & Reload:
     - `AppConfig::load_from(path: &Path) -> Self` (returns `Default` if missing or partially corrupt; parses valid fields gracefully)
     - `AppConfig::load_or_create_default() -> Self`
     - `AppConfig::save_to(&self, path: &Path) -> std::io::Result<()>` (atomic write via temp file in same dir + rename/replace on Windows)
     - `AppConfig::save(&self) -> std::io::Result<()>`
     - `pub struct ConfigWatcher` tracking `last_modified: Option<SystemTime>` and reloading only when file mtime changed.
   - **DiagnosticLogger:**
     - `DiagnosticLogger::new(log_path: PathBuf, enabled: bool)`
     - `set_enabled(&mut self, enabled: bool)`
     - `log_event(&self, app: &str, is_password: bool, event: &str, latency_us: u64, detail: &str)`
       - Does NOTHING when `!enabled` or `is_password == true`.
       - Never logs raw password text; rotates `debug.log` -> `debug.log.1` if size exceeds `1_048_576` bytes (1 MB).
       - Never panics on I/O errors.
   - Helper `AppConfig::resolve_mode_for(&self, app_exe: &str, site_host: Option<&str>) -> Option<ConfigLang>` (site takes precedence over app if present; case-insensitive lookup).

---

## Verification & Mandatory Self-Review Protocol
You MUST run **at least 2 complete self-review and self-fix passes** before finishing:
1. After writing the initial implementation and unit tests, run:
   ```powershell
   . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
   cargo test --workspace
   cargo clippy --workspace --all-targets -- -D warnings
   cargo build --workspace --release
   ```
2. **Self-Review Pass 1 (Edge Cases & False Positives):**
   Hunt specifically for bugs in:
   - Free-order Telex (`truongwf`, `truwowngf`, `tuongwr`, `dduocwj`, `nguoifw`, `quaanf`, `giowif`, `gioif`, `muonws` vs `muoons`)
   - Mức 2 typo repair false positives on English words (`sign`, `align`, `design`, `john`, `tech`, `switch`)
   - IT/Code shield (`snake_case`, `camelCase`, `obj.dir`, `git`, `docker`, `server`, `firewall`, `C:\Users\Phuc`, `v1.0.31`)
   - Double-key undo (`aaa`, `www`, `ass`, `caff`) and `Backspace` / `Escape` restore
   - `viet-config` TOML round-trip with special characters in macros (`"`, `\`, newlines, Vietnamese UTF-8) and atomic save overwriting existing file on Windows.
   Fix every edge case found.
3. **Self-Review Pass 2 (Latency, Panics, Clippy & Release Build):**
   Add unit tests covering all edge cases, add a latency check test ensuring 10,000 keystrokes complete in well under 1 second, verify zero `unsafe` in `viet-engine`, re-run `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo build --workspace --release`.

## Handoff Format
Return a compact structured handoff:
- STATUS: VERIFIED or FAILED
- SUMMARY
- FACTS
- EVIDENCE (exact commands run and outputs/test counts)
- ARTIFACTS (modified files)
- RISKS / UNCERTAINTIES
