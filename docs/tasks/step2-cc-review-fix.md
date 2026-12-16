# Task: Cross-Model Adversarial Review & Edge-Case Hardening for `viet-engine`

## Context & Strict Rules
- Repository root: `D:\AI\Antigravity\workspaces\VietRustIME`
- Toolchain activation in PowerShell before ANY `cargo` command:
  ```powershell
  . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
  ```
- **CRITICAL TOOL RULE:**
  - Read files with `read_file`.
  - Modify or create `.rs` files ONLY with `edit_file` / `write_file`! NEVER use `powershell` to edit or write `.rs` files!
  - Use `powershell` ONLY to run `cargo test` and `cargo clippy`.
- **SCOPE:** Only review/modify files under `crates/viet-engine/**` (do NOT touch `viet-config`, `viet-tsf`, `viet-tray`, `Cargo.toml`, or `docs/`).

## Your Job (Adversarial Code Reviewer + Edge-Case Fixer)
`viet-engine` currently passes all existing tests (`13` unit tests + `6` `heavy_qa` tests). Do a deep, skeptical review of:
- `crates/viet-engine/src/phonology.rs`
- `crates/viet-engine/src/telex.rs`
- `crates/viet-engine/src/typo.rs`
- `crates/viet-engine/src/shield.rs`
- `crates/viet-engine/src/lib.rs`

Hunt specifically for subtle real-world Vietnamese typing bugs, false positives, or edge cases:
1. **`qu` / `gi` corner cases:**
   - Test & verify: `quoocs` -> `quốc`, `quaanf` -> `quần`, `quynhf` -> `quỳnh`, `queen` -> `quên`, `quetj` -> `quẹt`, `gieets` -> `giết`, `gieeng` -> `giêng`, `giauf` -> `giàu`, `giux` -> `giũ`, `giuwx` -> `giữ`, `gif` -> `gì`, `giowf` -> `giờ`!
   - Watch carefully for `giowf` ("giờ") vs `giowif` ("giời") vs `gif` ("gì") vs `giof` ("giò") vs `guif` ("gùi")!
   - Watch for `quoocs` (`qu` + `o` + `o` + `c` + `s`): make sure `qu` doesn't block `oo` -> `ô` (`quốc`)!
2. **Free-order `ươ` / `uô` / `iê` / `yê` & delayed tone placement:**
   - Test & verify: `luowjn` -> `lượn`, `nuowngs` -> `nướng`, `ruouwj` -> `rượu`, `khuow` -> `khuơ`, `thuowr` -> `thuở`, `yeens` -> `yến`, `yeeu` -> `yêu`, `tuoong` -> `tuông`? Wait: `buoonf` -> `buồn`, `xuoongs` -> `xuống`, `cuoocj` -> `cuộc`, `nghieeng` -> `nghiêng`.
   - Watch for `ch` / `nh` / `ng` coda + tone repositioning when typing quickly, or pressing `Backspace` after `ươ` or `đ`!
3. **Auto-switch & IT/Code Shield false positives/negatives:**
   - Ensure common English words in `En` mode (`world`, `work`, `word`, `software`, `firewall`, `more`, `before`, `after`, `delete`, `never`, `better`, `wifi`, `json`, `swift`, `flow`, `diff`, `stuff`, `coffee`, `for`, `fix`, `job`, `zero`, `zone`, `zoom`, `dir`, `ls`, `cd`) are NOT hijacked to Vietnamese.
   - Ensure ambiguous short words (`to, on, in, no, an, me, do, go, so, we, he, at, is, it, my, by, or, as, of, if, up, us, ok, hi`) NEVER trigger mode switching in either direction.
   - Ensure `is_valid_vietnamese` + `repair_fast_typo` has no subtle panics or UTF-8 slicing issues.
4. **Action:**
   - Add a new integration test file `crates/viet-engine/tests/cc_review_qa.rs` containing at least 20 tricky regression assertions covering all categories above!
   - Fix any genuine bugs you uncover in `crates/viet-engine/src/*.rs` cleanly with `edit_file`.
   - Run:
     ```powershell
     . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
     cargo test --workspace --release
     cargo clippy --workspace --all-targets -- -D warnings
     ```

## Handoff Format
Return compact JSON with STATUS (`VERIFIED` or `FAILED`), SUMMARY, FACTS, EVIDENCE, RESULT, ARTIFACTS, RISKS, UNCERTAINTIES, NEXT_ACTION_IF_FAILED.
