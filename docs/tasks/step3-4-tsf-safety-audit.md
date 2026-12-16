# Task: COM & Crash-Safety Audit for `viet-tsf` (`viet_tsf.dll`)

## Strict Rules
- Repository root: `D:\AI\Antigravity\workspaces\VietRustIME`
- **READ-ONLY:** Do NOT call `write_file` or `edit_file`. Do NOT modify any files.
- Read ALL source files in `crates/viet-tsf/src/` (`lib.rs`, `factory.rs`, `register.rs`, `context.rs`, `edit.rs`, `service.rs`, `guids.rs`).
- Run via `powershell`:
  ```powershell
  . D:\AI\Antigravity\workspaces\VietRustIME\scripts\env.ps1
  cargo test --workspace --release
  cargo clippy --workspace --all-targets -- -D warnings
  ```

## Security & Crash-Safety Audit Checklist
Audit every line carefully for:
1. **100% `catch_unwind` coverage:** Does ANY `extern "system"` export (`DllMain`, `DllGetClassObject`, `DllCanUnloadNow`, `DllRegisterServer`, `DllUnregisterServer`) or COM trait method (`ITfTextInputProcessor`, `ITfTextInputProcessorEx`, `ITfKeyEventSink`, `ITfCompositionSink`, `ITfThreadMgrEventSink`, `ITfEditSession`, `IClassFactory`) lack `catch_unwind` or risk unwinding across FFI?
2. **Re-entrancy / `RefCell` borrow safety:** Is ANY `RefCell` borrow (`borrow()` / `borrow_mut()`) held across a COM call (`RequestEditSession`, `AdviseKeyEventSink`, `UnadviseKeyEventSink`, `AdviseSink`, `UnadviseSink`, `StartComposition`, `EndComposition`, `GetSelection`, `SetSelection`, `SetText`, etc.)?
3. **COM ref-counting & pointer safety:**
   - `DLL_REF_COUNT` increments/decrements balanced (`VietTextService`, `VietClassFactory`, `LockServer`)? Watch out for `fetch_sub` underflow or `DllCanUnloadNow` premature unload!
   - Null-pointer checks on `DllGetClassObject` (`rclsid`, `riid`, `ppv`) and `CreateInstance` (`riid`, `ppvobject`)?
   - `TF_SELECTION::range` (`ManuallyDrop`) properly taken/dropped without leaking COM pointers?
4. **Password / disabled context protection:** Does `is_password_or_disabled_context` run before key capture and before logging, and does it avoid reading text from password fields?
5. **Windows 11 TSF registration & AppContainer compatibility:** Are `CLSID`, `InProcServer32` (`ThreadingModel=Apartment`), `RegisterProfile`, and all 7 `TSF_CATEGORIES` (`IMMERSIVESUPPORT`, `SYSTRAYSUPPORT`, `COMLESS`, etc.) registered and unregistered cleanly?

## Deliverable
Return compact JSON (`STATUS: VERIFIED` or `FAILED`, `SUMMARY`, `FACTS`, `EVIDENCE`, `RESULT`, `ARTIFACTS`, `RISKS`, `UNCERTAINTIES`, `NEXT_ACTION_IF_FAILED`).
