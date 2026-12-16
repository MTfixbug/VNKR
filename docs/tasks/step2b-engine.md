# Task 2B: Implement `crates/viet-engine` for VietRustIME

## Context & Strict Scope
- Repository root: `D:\AI\Antigravity\workspaces\VietRustIME`
- Toolchain activation in PowerShell before ANY `cargo` command:
  ```powershell
  . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
  ```
- **ONLY create or modify files inside `crates/viet-engine/**`.**
- Keep **zero external crate dependencies** in `crates/viet-engine/Cargo.toml` (pure `std` Rust) and **`#![forbid(unsafe_code)]`** in `crates/viet-engine/src/lib.rs`.
- Do NOT touch `crates/viet-config`, `crates/viet-tsf`, `crates/viet-tray`, `Cargo.toml`, or `.cargo/**`.

## Local Open-Source References (ALREADY DOWNLOADED — DO NOT FETCH FROM INTERNET)
Read selectively from `docs/references/` as needed for proven rules and edge cases:
- `docs/references/gonhanh-engine-syllable.rs` & `gonhanh-engine-transform.rs` & `gonhanh-engine-validation.rs` & `gonhanh-data-english_dict.rs` (high-star Rust engine patterns)
- `docs/references/bamboo-bamboo.go` (tone refresh + free-order transformation concept)
- `docs/references/vikey-DECISIONS.md` (auto-switch EN/VI, programming-aware exceptions, undo, ambiguous short words)

---

## Exact Public API Contract (`crates/viet-engine`)
Keep `pub fn engine_version() -> &'static str` and expose:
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
// Default: enabled = true, modern_orthography = false, spell_check = true,
// restore_on_invalid = true, auto_switch = true, typo_repair = true, teencode = true, macros = empty.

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
    /// Host handles key normally (used when disabled, or boundary pressed with empty buffer).
    PassThrough,
    /// Replace active composition with `text` (`raw` is the raw typed ASCII sequence).
    UpdateComposition {
        text: String,
        raw: String,
        state: WordState,
    },
    /// Commit final word (with trailing `boundary` char appended if `boundary` was `Some(c)`).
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
And `pub struct TelexEngine` with:
- `pub fn new(config: EngineConfig) -> Self`
- `pub fn config(&self) -> &EngineConfig`
- `pub fn set_config(&mut self, config: EngineConfig)`
- `pub fn mode(&self) -> LangMode`
- `pub fn set_mode(&mut self, mode: LangMode)`
- `pub fn set_manual_mode(&mut self, mode: LangMode, now_ms: u64)` (sets mode & pauses auto-switch for 5000 ms)
- `pub fn is_auto_switch_paused(&self, now_ms: u64) -> bool`
- `pub fn process_char(&mut self, ch: char, now_ms: u64) -> KeyAction`
- `pub fn process_backspace(&mut self) -> KeyAction`
- `pub fn commit_boundary(&mut self, boundary: Option<char>, now_ms: u64) -> KeyAction`
- `pub fn escape_restore(&mut self) -> KeyAction`
- `pub fn reset(&mut self)`
- `pub fn current_raw(&self) -> &str`
- `pub fn current_text(&self) -> String`

---

## Core Behavioral Rules (Must Pass Every Case)

1. **Composition & Boundary Semantics (Unambiguous for TSF & Tests):**
   - If `!config.enabled`, `process_char` returns `KeyAction::PassThrough`.
   - When an active word is being typed (any ASCII letter, or token continuation), EVERY character inside the word emits `UpdateComposition { text, raw, state }` so the TSF host cleanly owns the active composition from the 1st character (no stale cursor tracking!).
   - When the active buffer is empty and a boundary char (`' '`, `'\n'`, `'\t'`, etc.) or non-word punctuation arrives: `process_char` returns `KeyAction::PassThrough`.
   - When the active buffer is non-empty and a true word boundary (`' '`, `'\n'`, `'\t'`, `','`, `';'`, `'!'`, `'?'`, `'('`, `')'`, `'"'`, etc.) arrives: `process_char` calls `commit_boundary(Some(ch), now_ms)` returning `KeyAction::Commit { text, switch_mode, reason }` where `text` is the finalized word + `ch` appended!
   - **IT/Code token continuity:** Characters `_`, `-`, `.`, `/`, `\`, `:`, `@`, `=`, `+`, `*`, `<`, `>`, `|`, `~`, digits `0..9` when attached to an active token (or starting a path/IP/flag like `/home`, `192.168`, `C:\`) MUST NOT trigger premature word commit; instead they immediately mark the active token `WordState::ItProtected`, restore its raw ASCII (`UpdateComposition { text: raw, raw, state: WordState::ItProtected }`), and wait until whitespace/newline/delimiters (`' '`, `'\t'`, `'\n'`, `','`, `';'`) to commit with `CommitReason::ItShield` and `switch_mode: None`. (Handle trailing sentence period cleanly if needed, e.g. `"trường."` ->Wait: if user types `"truongwf."`, `.` after a valid Vietnamese word should commit `"trường."` unless another alphanumeric follows? Actually simplest & safest: if `raw` was pure Vietnamese and user types `.` followed by space, `.` can be treated as sentence punctuation that commits `"trường."` EXCEPT if inside an IP/domain/version/method call like `obj.dir` or `v1.0.31` or `config.toml`! Or if `.` is typed right after `obj` -> `"obj."` (stays in composition or commits? Think: if user types `obj.dir `, on `.` if we treat `.` as token-continuation when previous token is raw/ASCII without Vietnamese diacritics OR even simpler: keep `.` as token continuation ONLY if `raw` is ASCII or contains no Vietnamese transforms? Better: if active word has Vietnamese diacritics, `.` commits `"trường."`; if active word has NO Vietnamese diacritics or is IT-like like `obj`, `v1`, `192`, `config`, `.` keeps `ItProtected`! Test BOTH `"truongwf."` -> `"trường."` AND `"obj.dir "` -> `"obj.dir "` AND `"192.168.1.1 "` -> `"192.168.1.1 "` AND `"config.toml "` -> `"config.toml "`!).

2. **Free-Order Telex (Telex-only, NO VNI):**
   - Must handle out-of-order modifiers & tones on fast typing:
     - `truongwf` -> `trường`, `truowngf` -> `trường`, `truowfng` -> `trường`, `truwowngf` -> `trường`
     - `tuongwr` -> `tưởng`, `chuwngf` -> `chừng`, `chungwf` -> `chừng`
     - `nuocws` -> `nước`, `dduocwj` -> `được`, `nguoiwf` -> `người`, `nguoifw` -> `người`
     - `cuoiws` -> `cưới`, `muonws` -> `mướn`, `muoons` -> `muốn`, `quyenrf` -> `quyền`
     - `giuongwf` -> `giường`, `thuyefn` -> `thuyền`, `hoacwj` -> `hoặc`, `xoanws` -> `xoắn`, `ngoacwj` -> `ngoặc`
     - Note `w` alone after consonant (`q`, `d`, `t`, `n`, `c`, `h`, `l`, `m`, `s`, `v`, `x`, `r`, `g`, `k`, `p`, `b`) or `uw`/`ow`/`aw`: `w` does NOT turn `u` into `ư` when followed by `o` unless `ơ` applies (`uow` -> `ươ`, `uo` + trailing `w` -> `ươ`, `oa` + `w` -> `oă` as in `hoacwj` -> `hoặc`, `xoanws` -> `xoắn`, `ngoacwj` -> `ngoặc`!).
     - Tone placement: old-style default (`hoaf` -> `hòa`, `thuys` -> `thúy`, `khoef` -> `khỏe`, `toanf` -> `toàn`), modern (`hoà`, `thuý`, `khoẻ`).
     - `qu` / `gi` rules: `quar` -> `quả`, `quas` -> `quá`, `quaanf` -> `quần`, `giaf` -> `già`, `gif` -> `gì`, `giowif` -> `giời`, `gioif` -> `giòi`.
     - Capitalization preservation: `Truongwf` -> `Trường`, `TRUONGWF` -> `TRƯỜNG`, `DDuocwj` -> `Được`, `DDUOCWJ` -> `ĐƯỢC`.
     - Double-key escape/undo: `aaa` -> `aa`, `eee` -> `ee`, `ooo` -> `oo`, `ddd` -> `dd`, `www` -> `ww`, `ass` -> `as`, `caff` -> `caf`, `aww` -> `aw`, `z` removes tone.

3. **Mức 2 Fast-Typing Typo / Transposition Repair:**
   - When `typo_repair == true` and `mode == Vi`:
     - Repair final digraph transpositions `gn` -> `ng`, `hn` -> `nh`, `hc` -> `ch` when the repaired word is a valid Vietnamese syllable AND the word either already carries a Vietnamese tone/diacritic or clearly represents a transposed Vietnamese syllable (`miếgn` / `mieesgn` -> `miếng`, `tiếgn` -> `tiếng`, `trườgn` -> `trường`, `đườgn` -> `đường`, `hướgn` -> `hướng`, `khôgn` -> `không`, `côgn` -> `công`, `cũgn` -> `cũng`, `nhưgn` -> `nhưng`, `thàhn` -> `thành`, `tìhn` -> `tình`, `chíhn` -> `chính`, `bệhn` -> `bệnh`, `sạhc` / `sahcj` -> `sạch`, `cáhc` -> `cách`, `thíhc` -> `thích`).
     - NEVER corrupt English words (`sign`, `align`, `design`, `assign`, `resign`, `benign`, `foreign`, `john`, `cohn`, `tech`, `such`, `much`, `rich`, `which`, `watch`, `switch`, `branch`).

4. **Strict Vietnamese Phonology + IT/Code Shield + Auto-Switch EN ↔ VI:**
   - Strict phonology validator (`c/k`, `g/gh`, `ng/ngh`, `qu/gi`, valid vowel nuclei + codas, stop-coda tone rule `c/ch/p/t` only `sắc`/`nặng`).
   - **IT/Code Shield:**
     - Structural triggers (`_`, internal uppercase like `camelCase`, digits, `/`, `\`, `:`, `@`, `=`, `+`, `*`, `<`, `>`, `|`, `~`, `.` / `-` in code/host tokens) -> `ItProtected` (`CommitReason::ItShield`, `switch_mode: None`).
     - Built-in static keyword shield (case-insensitive) for common CLI/dev/infra terms (`git`, `docker`, `kubectl`, `ssh`, `sudo`, `pwsh`, `powershell`, `cargo`, `rustc`, `rustup`, `python`, `pip`, `npm`, `node`, `const`, `var`, `let`, `fn`, `pub`, `impl`, `struct`, `enum`, `async`, `await`, `server`, `firewall`, `software`, `browser`, `windows`, `linux`, `ubuntu`, `proxmox`, `vmware`, `cisco`, `fortinet`, `router`, `switch`, `vlan`, `subnet`, `config`, `status`, `commit`, `branch`, `merge`, `build`, `script`, `admin`, `network`, `storage`, `backup`, `restore`, `cluster`, `nginx`, `redis`, `postgres`, `json`, `yaml`, `toml`, `http`, `https`, `localhost`, `ping`, `curl`, `grep`, `tmux`, `vim`, `nvim`, `bash`, `zsh`, `wsl`, `winget`, `choco`, `check`, `drop`, `packet`).
   - **Auto-Switch EN ↔ VI** (when `auto_switch == true` and NOT paused via `set_manual_mode` within 5000 ms):
     - VI → EN: invalid Vietnamese OR clear English word/cluster (`more`, `this`, `makes`, `sense`, `word`, `work`, `world`, `where`, `when`, `what`, `with`, `from`, `have`, `hello`, `file`, `folder`, `code`, `error`, `fixed`, `issue`, `review`, `update`, `install`, `delete`, `start`, `stop`, `user`, `port`, `host`, `proxy`, `token`, `cache`, `memory`, `thread`, `process`, `system`, `service`, `client`, `driver`, `kernel`, `thanks`, `sorry`, `please`) restores raw ASCII and returns `CommitReason::AutoSwitchToEn` with `switch_mode: Some(LangMode::En)`.
     - EN → VI: unmistakable Vietnamese Telex typed in `En` mode (`chafo`->`chào`, `truongwf`->`trường`, `duocwj`->`được`, `khoong`->`không`, `nguoifw`->`người`, `tieengs`->`tiếng`, `vieetj`->`việt`, `giups`->`giúp`, `nhuwng`->`nhưng`, `nhieefu`->`nhiều`, `minhf`->`mình`, `chajy`->`chạy`, `xem`? No, `xem` is ambiguous ASCII, wait for Telex-transformed Vietnamese like `dduocj`, `chafo`, `giups`, `laif` -> `lại`!) switches to `Some(LangMode::Vi)` with `CommitReason::AutoSwitchToVi`.
     - Ambiguous short ASCII words (`to, on, in, no, an, me, do, go, so, we, he, at, is, it, my, by, or, as, of, if, up, us, a, i`) NEVER trigger a mode switch!
   - **Teencode:** (`zui`, `zẻ`, `zậy`, `dzô`, `gòy`, `thík`, `đc`, `k`, `ko`, `dc`) allowed when `teencode == true`, without breaking English `zero`, `zone`, `zoom`, `look`, `book`, `zoo`.
   - **Macro Expansion & Undo:**
     - Macros expand on commit (`CommitReason::MacroExpanded`).
     - `process_backspace()` immediately after `AutoSwitchToEn`, `AutoSwitchToVi`, `TypoRepaired`, or `MacroExpanded` emits `KeyAction::UndoLast { replace_len_utf16, replacement, restored_mode }` restoring raw text (+ trailing boundary char if one was committed) and restoring previous `LangMode`!

## Verification & Self-Review (2 Passes)
1. Implement `crates/viet-engine` cleanly across modular files (`lib.rs`, `telex.rs`, `phonology.rs`, `shield.rs`, `typo.rs`).
2. Run:
   ```powershell
   . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
   cargo test -p viet-engine
   cargo clippy -p viet-engine --all-targets -- -D warnings
   ```
3. Self-review & fix edge cases (2 passes), add thorough unit tests + latency test (< 1 ms/keystroke), and verify `cargo build --workspace --release` passes cleanly.

## Handoff Format
Return compact JSON with STATUS (`VERIFIED` or `FAILED`), SUMMARY, FACTS, EVIDENCE, RESULT, ARTIFACTS, RISKS, UNCERTAINTIES, NEXT_ACTION_IF_FAILED.
