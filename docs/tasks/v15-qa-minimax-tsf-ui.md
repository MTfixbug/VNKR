# Read-Only TSF Key Matrix & Win32 UI Layout/DPI/Leak Audit (VietRustIME v1.5)

Perform a strict **READ-ONLY** deep audit of `crates/viet-tsf/src/`, `crates/viet-tray/src/`, and `crates/viet-setup/src/`. Do NOT modify any repository files and do NOT execute `VietRustIME-Setup.exe` or `install.ps1`!

Audit carefully:
1. **TSF Key Event Matrix (`crates/viet-tsf/src/service.rs`, `edit.rs`, `register.rs`, `context.rs`)**:
   - Shortcuts: `Win+key` (`VK_LWIN`/`VK_RWIN`), `Ctrl+key`, `Alt+key`, `Ctrl+Shift` chord toggle, `Alt+Z`, `Alt+\``.
   - Number row & symbols: `0-9`, `Shift+0..9` (`)!@#$%^&*(`), OEM `- = [ ] \ ; ' , . / \``, Numpad `VK_NUMPAD0..9`, both with standard US HKL and `is_legacy_vi_layout_active()` (`0x042A`).
   - Editing/Navigation: `Enter`, `Tab`, `Backspace` (mid-word, emptying composition to 0 chars, after Space), `Escape`, `Delete`, `Home/End/Arrow/PgUp/PgDn`.
   - Password/disabled context isolation, `catch_unwind` coverage, `RefCell` scoping, `DllRefGuard` & `ITfRange` ref-counting.
2. **Win32 Tray UI & Setup UI Pixel/DPI/GDI Audit (`viet-tray/src/{main.rs,settings_ui.rs}`, `viet-setup/src/{main.rs,ops.rs}`)**:
   - Check `--open-settings` flag in `viet-tray/src/main.rs` and confirm normal launch stays tray-only.
   - Check EVERY control bounding box (`[x, y, w, h]`) in `settings_ui.rs` (compact height `304`, expanded height `626`, footer buttons, labels like `"Nhớ theo ứng dụng (code.exe = En):"` & `"Sửa lỗi gõ nhanh (trườgn → trường, ddiemr → điểm)"`) and `viet-setup/src/main.rs` (`470x258`, conflict warning text) for potential text truncation at 96/120/144 DPI (`Segoe UI` -13px).
   - Check GDI/USER resource lifecycle (`LOGO_ICON`, `HFONT`, `HBRUSH`, `HPEN`, `TIMERS`, `WS_EX_LAYERED` alpha fade, `WM_DRAWITEM` owner buttons), conflict detection (`detect_conflicting_imes`), and complete `HKLM`/`HKCU` uninstall cleanup.
3. Run `. scripts/env.ps1; cargo test -p viet-tsf -p viet-tray -p viet-setup --release; cargo clippy --workspace --all-targets -- -D warnings`.

Report every genuine defect/edge-case cleanly in standard 9-field JSON handoff.
