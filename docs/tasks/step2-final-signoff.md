# Task: Final Fast Sign-Off Review of `viet-engine` Hardening

## Strict Rules
- Repository root: `D:\AI\Antigravity\workspaces\VietRustIME`
- **READ-ONLY:** Do NOT call `write_file` or `edit_file`. Do NOT read `docs/references/`.
- Read ONLY:
  - `crates/viet-engine/src/typo.rs`
  - `crates/viet-engine/src/lib.rs` (lines 280–450)
  - `crates/viet-engine/src/phonology.rs` (lines 515–645)
- Run via `powershell`:
  ```powershell
  . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
  cargo test --workspace --release
  cargo clippy --workspace --all-targets -- -D warnings
  ```
- Inspect specifically:
  1. `repair_fast_typo` & `try_upgrade_uo_horn` in `typo.rs` (separated `g-f-n` swap + `uwo` -> `uwow` upgrade): any panic, false positive on English, or edge-case hazard?
  2. `commit_boundary` (`last_undo = None` on empty-buffer delimiter pass-through) and `can_continue_it_token` (`'.'` / `':'` handling) in `lib.rs`.
  3. `is_valid_rhyme` / `is_valid_vietnamese_impl` (`qu` + `y` + `p/t/ch/nh`, `đắk/lắk/krông`) in `phonology.rs`.

## Deliverable
Return compact JSON (`STATUS: VERIFIED` or `FAILED`, `SUMMARY`, `FACTS`, `EVIDENCE`, `RESULT`, `ARTIFACTS`, `RISKS`, `UNCERTAINTIES`, `NEXT_ACTION_IF_FAILED`).
