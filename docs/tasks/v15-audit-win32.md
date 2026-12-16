# Read-Only COM / Win32 / Installer Audit — VietRustIME v1.5

Perform a strict **READ-ONLY** audit of `crates/viet-tsf/src/`, `crates/viet-tray/src/`, and `crates/viet-setup/src/`. Do NOT modify any files or execute `install.ps1` / `VietRustIME-Setup.exe`.

## Checklist to verify
1. **TSF COM & Keyboard Layout (`viet-tsf/src/`)**:
   - Verify `register.rs` passes `hklSubstitute = 0x04090409` / `dwPreferredLayout = 0x00000409`, keeps rollback on partial failure, and `unregister_server` cleans up cleanly.
   - Verify `service.rs` translates keys via US QWERTY HKL (`00000409`, flag `0x4`) and that the `is_legacy_vi_layout_active()` defense-in-depth guard handles number row `0-9`, symbols `- = [ ] \ ; ' , . / \`` cleanly without swallowing Ctrl/Alt shortcuts or composition keys.
   - Verify `edit.rs` closes `ITfComposition` cleanly when `UpdateCompositionSession` receives empty `text_utf16` on Backspace, retains `DllRefGuard` and `ManuallyDrop::take` fix on `set_caret_at_end`.
   - Verify 100% `catch_unwind` coverage and `RefCell` borrow scoping across COM calls.
2. **Win32 Tray & Settings UI (`viet-tray/src/`)**:
   - Verify PerMonitorV2 manifest (`viet-tray.manifest`) has NO `requireAdministrator`.
   - Check `settings_ui.rs` for GDI/USER handle leaks (`HBRUSH`, `HPEN`, `HFONT`, `HICON`), timer cleanup (`KillTimer` in `WM_DESTROY`), `SetWindowLongPtrW` subclassing safety, DPI scaling at 100%/125%/150%, and `WM_CTLCOLORSTATIC` / `WM_DRAWITEM` correctness.
3. **Single-file Setup & Uninstall (`viet-setup/src/`)**:
   - Check `detect_conflicting_imes()` and `stop_conflicting_imes()`, `install()` (AppContainer `icacls` + `regsvr32 /s` + `HKCU Run` + Uninstall registry entry), and `uninstall()` (including `TIP\{CLSID}` + delayed delete for locked files).
   - Check `viet-setup/src/main.rs` for GDI/USER leaks and absence of `"By TanPhuc"` text anywhere.
4. Run `. scripts/env.ps1; cargo test -p viet-tsf -p viet-tray -p viet-setup --release; cargo clippy --workspace --all-targets -- -D warnings`.

Return standard 9-field handoff JSON (`STATUS`, `SUMMARY`, `FACTS`, `EVIDENCE`, `RESULT`, `ARTIFACTS`, `RISKS`, `UNCERTAINTIES`, `NEXT_ACTION_IF_FAILED`).
