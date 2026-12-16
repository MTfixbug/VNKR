# Task 2B-1: Implement `viet-engine` Core Telex + Phonology (Part 1 of 2)

## Context & Strict Scope
- Repository root: `D:\AI\Antigravity\workspaces\VietRustIME`
- Toolchain activation in PowerShell before ANY `cargo` command:
  ```powershell
  . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
  ```
- **ONLY create or modify files inside `crates/viet-engine/**`.**
- Keep **zero external crate dependencies** in `crates/viet-engine/Cargo.toml` and **`#![forbid(unsafe_code)]`** in `crates/viet-engine/src/lib.rs`.
- Do NOT waste time fetching from the internet; local reference files are already in `docs/references/` (`gonhanh-engine-syllable.rs`, `gonhanh-engine-transform.rs`, `gonhanh-engine-validation.rs`, `bamboo-bamboo.go`, `vikey-DECISIONS.md`). Read only what you need quickly.
- Write files cleanly using `write_file` / `edit_file` (avoid slow PowerShell append loops).

## Goal of Part 1
Build the public API skeleton + **Free-order Telex engine** (`crates/viet-engine/src/telex.rs`) + **Strict Vietnamese Phonology validator** (`crates/viet-engine/src/phonology.rs`) + initial `crates/viet-engine/src/lib.rs`, passing `cargo test -p viet-engine` and `cargo clippy -p viet-engine --all-targets -- -D warnings`. (Part 2 right after this will wire in Typo Repair, IT/Code Shield, Auto-switch EN/VI, Teencode, Macros, and Undo.)

## Exact Public API (`crates/viet-engine/src/lib.rs`)
Keep `pub fn engine_version() -> &'static str` and expose:
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LangMode { Vi, En }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineConfig {
    pub enabled: bool,
    pub modern_orthography: bool, // false = old style (hòa, thúy)
    pub spell_check: bool,        // true
    pub restore_on_invalid: bool, // true
    pub auto_switch: bool,        // true
    pub typo_repair: bool,        // true
    pub teencode: bool,           // true
    pub macros: BTreeMap<String, String>,
}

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
    PassThrough,
    UpdateComposition { text: String, raw: String, state: WordState },
    Commit { text: String, switch_mode: Option<LangMode>, reason: CommitReason },
    UndoLast { replace_len_utf16: usize, replacement: String, restored_mode: Option<LangMode> },
}
```
And `pub struct TelexEngine` with `new`, `config`, `set_config`, `mode`, `set_mode`, `set_manual_mode(mode, now_ms)`, `is_auto_switch_paused(now_ms)`, `process_char(ch, now_ms)`, `process_backspace()`, `commit_boundary(boundary, now_ms)`, `escape_restore()`, `reset()`, `current_raw()`, `current_text()`.

## Core Requirements for Part 1 (`telex.rs` & `phonology.rs`)
1. **Free-Order Telex Engine (`telex.rs`) — Telex-only, NO VNI:**
   - Must reconstruct/transform from the raw keystroke buffer cleanly so ANY typing order of modifiers (`w`, `a/e/o` circumflex, `d`->`đ`) and tones (`s/f/r/x/j/z`) produces the exact Vietnamese word:
     - `truongwf` -> `trường`, `truowngf` -> `trường`, `truowfng` -> `trường`, `truwowngf` -> `trường`
     - `tuongwr` -> `tưởng`, `chuwngf` -> `chừng`, `chungwf` -> `chừng`
     - `nuocws` -> `nước`, `dduocwj` -> `được`, `nguoiwf` -> `người`, `nguoifw` -> `người`
     - `cuoiws` -> `cưới`, `muonws` -> `mướn` (horn `ươ`), `muoons` -> `muốn` (circumflex `uô`)
     - `quyenrf` -> `quyền`, `giuongwf` -> `giường`, `thuyefn` -> `thuyền`
     - `hoacwj` -> `hoặc`, `xoanws` -> `xoắn`, `ngoacwj` -> `ngoặc`
   - **Tone placement:**
     - Old style default (`modern_orthography = false`): `hoaf` -> `hòa`, `thuys` -> `thúy`, `khoef` -> `khỏe`, `toanf` -> `toàn`, `quyf` -> `quỳ`.
     - New style (`modern_orthography = true`): `hoaf` -> `hoà`, `thuys` -> `thuý`, `khoef` -> `khoẻ`.
     - `qu` / `gi`: `quar` -> `quả`, `quas` -> `quá`, `quaanf` -> `quần`, `giaf` -> `già`, `gif` -> `gì`, `giowif` -> `giời`, `gioif` -> `giòi`.
   - **Capitalization preservation:**
     - `Truongwf` -> `Trường`, `TRUONGWF` -> `TRƯỜNG`, `DDuocwj` -> `Được`, `DDUOCWJ` -> `ĐƯỢC`.
   - **Double-key escape/undo:**
     - `aaa` -> `aa`, `eee` -> `ee`, `ooo` -> `oo`, `ddd` -> `dd`, `www` -> `ww`, `ass` -> `as`, `caff` -> `caf`, `aww` -> `aw`, `z` removes tone.

2. **Strict Vietnamese Phonology (`phonology.rs`):**
   - `pub fn is_valid_vietnamese(syllable: &str, allow_teencode: bool) -> bool` (plus helper returning parsed onset/nucleus/coda/tone).
   - Validates:
     - Onsets: `""`, `b, c, ch, d, đ, g, gh, gi, h, k, kh, l, m, n, ng, ngh, nh, p, ph, qu, r, s, t, th, tr, v, x` (plus `z`, `dz` only for whitelisted teencode when `allow_teencode == true`).
     - Orthography: `k/gh/ngh` before `i, e, ê` (and `k` before `y`); `c/g/ng` NOT before `i, e, ê`.
     - Valid vowel nuclei (mono/di/triphthongs with proper circumflex/horn/breve combinations) and codas (`""`, `c, ch, m, n, ng, nh, p, t`).
     - Stop-coda tone rule: syllables ending in `c, ch, p, t` ONLY allow `sắc` or `nặng`.
     - Note `ch/nh` codas only occur after `a, ê, i` (e.g. `ách, ếch, ích, anh, ênh, inh`).

3. **Tests & Verification:**
   - Unit tests for all free-order Telex cases above, capitalization, double-key undo, `qu`/`gi`, old/new orthography, and `phonology.rs` positive & negative cases.
   - Run:
     ```powershell
     . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
     cargo test -p viet-engine
     cargo clippy -p viet-engine --all-targets -- -D warnings
     ```

## Handoff Format
Return compact JSON with STATUS (`VERIFIED` or `FAILED`), SUMMARY, FACTS, EVIDENCE, RESULT, ARTIFACTS, RISKS, UNCERTAINTIES, NEXT_ACTION_IF_FAILED.
