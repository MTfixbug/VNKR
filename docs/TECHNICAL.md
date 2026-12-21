# Tài liệu Kỹ thuật VNKR (`1.9.1`)

Tài liệu tham chiếu kiến trúc nội bộ, cấu trúc mã nguồn, COM/TSF interfaces, cấu hình Registry và thông số đóng gói cho **VNKR** (*Vietnam Keyboard Rust*, tác giả: **Phùng Tấn Phúc**).

---

## 1. Tổng quan kiến trúc

**VNKR** là bộ gõ tiếng Việt Telex (Unicode) viết bằng **Rust** (`edition = 2021`, target `x86_64-pc-windows-gnu` liên kết tĩnh không phụ thuộc `.NET` hay MinGW runtime DLL), tích hợp với Windows 11 qua **Text Services Framework (TSF)** dưới dạng In-Process COM Server (`Apartment` threading).

- **Tách lớp xử lý:** Lõi ngôn ngữ (`viet-engine`, `#![forbid(unsafe_code)]`) và lớp cấu hình (`viet-config`, thuần `std`) tách hoàn toàn khỏi lớp Win32/COM (`viet-tsf`, `viet-tray`, `viet-setup`).
- **Hỗ trợ AppContainer / UWP / Admin:** Bộ cài cấp quyền đọc-thực thi cho `*S-1-15-2-1` (AppContainer) và đăng ký TSF categories chuẩn (`GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT`, `GUID_TFCAT_TIPCAP_SECUREMODE`, `GUID_TFCAT_TIPCAP_COMLESS`, `GUID_TFCAT_TIPCAP_UIELEMENTENABLED`, ...), cho phép gõ trong Win32, Chromium/Firefox, Electron, UWP, Windows Terminal và app chạy quyền Administrator.

---

## 2. Cấu trúc mã nguồn (Repository Structure)

```text
VNKR/
├── Cargo.toml                         # Workspace 5 crate + profile release (opt-level=3, thin LTO, strip symbols)
├── Cargo.lock                         # Khóa phiên bản phụ thuộc (windows 0.58, ...)
├── README.md                          # Tổng quan, hướng dẫn cài đặt, sử dụng và xử lý sự cố
├── .cargo/config.toml                 # Target mặc định x86_64-pc-windows-gnu
├── assets/
│   ├── logo.ico                       # Icon nhúng vào DLL/EXE
│   ├── logo.png / logo.jpg            # Logo gốc VNKR
├── scripts/
│   ├── env.ps1                        # Nạp RUSTUP_HOME, CARGO_HOME, PATH (Rust + w64devkit)
│   ├── build-installer.ps1            # Build viet-tsf, viet-tray, viet-setup -> dist\VNKR-Setup.exe
│   ├── install.ps1                    # Script hỗ trợ cài đặt phát triển
│   └── uninstall.ps1                  # Script hỗ trợ gỡ cài đặt phát triển
├── docs/
│   ├── TECHNICAL.md                   # Tài liệu kiến trúc & thông số kỹ thuật (tệp này)
│   ├── SPEC.md                        # Đặc tả kiến trúc ban đầu
│   └── tasks/                         # Hồ sơ audit & QA qua các mốc phát triển
└── crates/
    ├── viet-engine/                   # [Pure Rust, #![forbid(unsafe_code)]] Lõi xử lý Telex & ngôn ngữ
    │   ├── Cargo.toml
    │   ├── src/
    │   │   ├── lib.rs                 # TelexEngine state machine, macro, auto-switch, try_recompose_word, lookback, retroactive 2-word fixes
    │   │   ├── fst_dict.rs            # Sorted Front-Coded Block Dictionary (5,069 từ Anh/IT, 26 KB, <0.01 ms, zero unsafe/heap)
    │   │   ├── en_dict_data.bin       # Dữ liệu từ điển nén nhúng qua include_bytes! (sinh từ scripts/build_en_fst.py)
    │   │   ├── bigram.rs              # Bilingual Bigram Disambiguator (KeepEnglish / ForceVietnamese + sửa ngược)
    │   │   ├── proofread.rs           # Selection Proofread 6 tầng: Immutable Span Masking Tokenizer + khôi phục Telex + cặp 2 từ
    │   │   ├── cf_html.rs             # Pure-Rust CF_HTML text-node rewriter, tính lại byte offset UTF-8 chuẩn Windows
    │   │   ├── telex.rs               # Biến đổi Telex/VNI, TelexOptions, reconstruct_telex_from_unicode
    │   │   ├── phonology.rs           # Phân tích âm tiết tiếng Việt, tone index, kiểm tra hợp lệ & Teencode
    │   │   ├── typo.rs                # Sửa lỗi gõ nhanh Mức 2 (repair_fast_typo + QWERTY slip repairs)
    │   │   ├── predict.rs             # Dự đoán & sửa lỗi theo ngữ cảnh VN/EN (Safety Invariants 1 & 2, opt-in)
    │   │   └── shield.rs              # IT/Code Shield & từ điển nhận diện tiếng Anh
    │   └── tests/
    │       ├── bench_15_criteria.rs   # Benchmark hiệu năng thực tế & độ chính xác lõi
    │       ├── cc_review_qa.rs        # Test hồi quy EN mode, qu/gi, biên nguyên âm
    │       ├── corpus_en_vi.rs        # Corpus >200 âm tiết Việt, >150 thuật ngữ Anh/IT, fuzz 100k phím
    │       ├── heavy_qa.rs            # Test Backspace, Teencode, IT Shield, fuzz 50k phím
    │       ├── v1_5_1_torture.rs      # Test chữ hoa, từ nối gạch ngang, lặp phụ âm tiếng Anh
    │       ├── v1_5_regressions.rs    # Test hàng phím số QWERTY, as -> á, free-order Telex
    │   │   ├── v1_7_smart_predict.rs  # Test đoán từ ngữ cảnh VN/EN và giữ nguyên cặp hợp lệ
    │   │   ├── v1_8_vni_and_predict.rs # Test VNI, ia-swap, checked-coda
    │   │   ├── v1_9_master_suite.rs   # Test Mốc 1.4: overlap EN/IT, teencode, QWERTY typos, 2-word context, syntax/passwords
    │   │   └── v1_9_adversarial.rs    # Test đối kháng Mốc 3.6: CF_HTML UTF-8, nested code/pre, masking, learned whitelist
    ├── viet-config/                   # [Pure std] Quản lý cấu hình & log chẩn đoán
    │   ├── Cargo.toml
    │   └── src/
    │       └── lib.rs                 # AppConfig, ConfigLang, ToggleHotkey, TOML parser/writer nguyên tử, ConfigWatcher, DiagnosticLogger
    ├── viet-tsf/                      # [cdylib COM DLL] Cầu nối Windows 11 Text Services Framework
    │   ├── Cargo.toml
    │   └── src/
    │       ├── lib.rs                 # DllMain, DllGetClassObject, DllCanUnloadNow, DllRegisterServer/UnregisterServer
    │       ├── factory.rs             # COM IClassFactory (VietClassFactory)
    │       ├── guids.rs               # CLSID, Profile GUID, DisplayAttr GUID, LangBar GUID, LANGID, WM_APP_MODE_CHANGED
    │       ├── register.rs            # Ghi/xóa HKLM CLSID, RegisterProfile (US QWERTY substitute), TSF categories
    │       ├── service.rs             # VietTextService, HotkeyTracker, ITfKeyEventSink, ITfCompositionSink, ITfThreadMgrEventSink
    │       ├── edit.rs                # 7 lớp ITfEditSession thao tác văn bản, selection & caret trong TSF
    │       ├── display_attr.rs        # ITfDisplayAttributeProvider & TF_LS_NONE (ẩn gạch dưới)
    │       ├── langbar.rs             # ITfLangBarItemButton vẽ icon V/E trên thanh ngôn ngữ Windows
    │       └── context.rs             # Lấy tên .exe, domain trình duyệt, kiểm tra password/disabled, đọc Event config
    ├── viet-tray/                     # [Win32 GUI EXE] Ứng dụng khay hệ thống & Cài đặt
    │   ├── Cargo.toml
    │   ├── build.rs                   # Biên dịch resource (.rc + manifest PerMonitorV2) qua windres
    │   ├── viet-tray.rc / .manifest
    │   └── src/
    │       ├── main.rs                # System Tray icon V/E (click trái đổi V↔E, click đúp mở Cài đặt), menu, cập nhật, ConfigReload Event
    │       ├── tip_profile.rs         # Đăng ký bền vững VNKR vào WinUserLanguageList, Set-WinDefaultInputMethodOverride & ActivateProfile
    │       ├── proofread_runner.rs    # Safe Clipboard Fallback 6 tầng (IS_PROOFREADING, wait modifiers 300ms, RAII snapshot, CF_HTML)
    │       ├── diff_popup.rs          # Native Win32 Toast (non-activating) & Diff Popup cho CF_HTML phức tạp
    │       ├── updater.rs             # Kiểm tra GitHub Releases API & tải bộ cài HTTPS qua WinHTTP
    │       ├── settings_ui.rs         # Cửa sổ Cài đặt Win32 thuần (Thu gọn / Mở rộng, Default Mode, Proofread Hotkey)
    │       ├── autostart.rs           # Đồng bộ khóa HKCU\...\Run\VNKR
    │       └── format.rs              # Parse/format multiline Macros, Per-App, Per-Site
    └── viet-setup/                    # [Win32 GUI/CLI EXE] Bộ cài & gỡ cài đặt đơn tệp (UAC)
        ├── Cargo.toml
        ├── build.rs                   # Nhúng target/release/viet_tsf.dll, viet-tray.exe, logo.ico + UAC manifest
        ├── viet-setup.rc / .manifest
        └── src/
            ├── lib.rs                 # Re-export module ops phục vụ unit test
            ├── ops.rs                 # Install/uninstall, UWP ACL (icacls), regsvr32, xử lý file khóa, dọn bản cũ
            └── main.rs                # Giao diện Win32 bộ cài & bộ phân tích tham số CLI
```

---

## 3. Luồng xử lý & Giao diện COM/TSF

### 3.1 Luồng xử lý phím bấm
1. **Lọc ngữ cảnh & phím nóng (`OnTestKeyDown` / `OnKeyDown`):**
   - Kiểm tra `ES_PASSWORD` (`0x0020`) và các compartment TSF (`GUID_COMPARTMENT_KEYBOARD_DISABLED`, `GUID_COMPARTMENT_EMPTYCONTEXT`); tại ô mật khẩu engine lập tức reset và trả `FALSE`.
   - `HotkeyTracker` theo dõi phím nóng `Ctrl + Shift` (chỉ kích hoạt khi nhả sạch phím mà không có phím phụ khác như `Ctrl+Shift+C`), hoặc `Alt + Z` / ``Alt + ` ``.
   - `is_ctrl_vk` / `is_alt_vk` / `is_win_vk` và các phím điều hướng/commit (`Tab`, `Home`, `End`, mũi tên, `Delete`) kết thúc composition sạch trước khi nhường phím cho ứng dụng.
2. **Bảo vệ vùng chọn (`Ctrl+A` / bôi đen):**
   - Khi nhấn `Backspace` hoặc gõ đè trong lúc đang có composition (`has_raw || has_comp`), `HasNonEmptySelectionSession` kiểm tra `!range.IsEmpty(ec)`. Nếu có vùng chọn, `abandon_composition_preserving_selection` reset engine và gọi `EndCompositionSession` mà **không** đặt caret về cuối từ, trả phím cho ứng dụng xóa toàn bộ vùng chọn.
3. **Xử lý `Enter` (`VK_RETURN`) khi đang ghép dở từ:**
   - Khi đang có buffer/composition chưa commit và không có vùng chọn, `OnTestKeyDown` giữ `VK_RETURN` (`TRUE`); `OnKeyDown` gọi `commit_current_if_any` (chạy đồng bộ `CommitCompositionSession` để kết thúc composition và bỏ qua `SetText`/`set_caret_at_end` nếu chuỗi trong range đã khớp) rồi phát lại `VK_RETURN` qua `replay_enter_key` (`SendInput`, fallback `PostMessageW`), giúp ứng dụng chat Electron/Chromium (như Zalo) nhận `Enter` với `isComposing == false`.
4. **Chuẩn hóa QWERTY & tái dựng dấu từ đã chốt:**
   - Dịch phím bằng `ToUnicodeEx(..., us_qwerty_hkl())` kết hợp `is_legacy_vi_layout_active()` để hàng số `1–0` không bị biến dạng.
   - Khi buffer rỗng ngay sau từ tiếng Việt trước con trỏ, `try_recompose_word` kết hợp `PeekWordBeforeCaretSession` và `RecomposeBeforeCaretSession` cho phép lùi lại sửa dấu trực tiếp (`sữa + r → sửa`).

### 3.2 Giao diện COM & 7 `ITfEditSession`
- **COM Interfaces trong `viet-tsf`:**
  - `VietClassFactory`: `IClassFactory` (`CreateInstance`, `LockServer`).
  - `VietTextService`: `ITfTextInputProcessor`, `ITfTextInputProcessorEx`, `ITfKeyEventSink`, `ITfCompositionSink`, `ITfThreadMgrEventSink`, `ITfDisplayAttributeProvider`.
  - `VnkrLangBarButton`: `ITfLangBarItem`, `ITfLangBarItemButton`, `ITfSource`.
  - `VnkrDisplayAttributeInfo` / `VnkrEnumDisplayAttributeInfo`: `ITfDisplayAttributeInfo`, `IEnumTfDisplayAttributeInfo`.
- **10 lớp `ITfEditSession` ([crates/viet-tsf/src/edit.rs](../crates/viet-tsf/src/edit.rs)):**
  1. `UpdateCompositionSession`: tạo hoặc cập nhật chuỗi đang ghép, gắn `GUID_DISPLAY_ATTR_VNKR` (`TF_LS_NONE` khi `show_underline = false`) và đặt caret cuối từ.
  2. `CommitCompositionSession`: kiểm tra text hiện có (tối đa 64 UTF-16 units), chỉ ghi đè khi khác và gọi `EndComposition`.
  3. `EndCompositionSession`: kết thúc composition hiện tại mà giữ nguyên selection.
  4. `UndoLastSession`: hoàn nguyên về từ gốc hoặc thực hiện sửa ngược 2 từ nguyên tử (`đặt biết ` → `đặc biệt `, `bú ram ` → `bus ram `).
  5. `PeekWordBeforeCaretSession`: đọc lùi tối đa 16 UTF-16 units trước con trỏ để phục vụ sửa dấu từ đã chốt.
  6. `RecomposeBeforeCaretSession`: thay thế từ đã chốt ngay trước con trỏ bằng composition mới (kể cả sau click chuột nếu từ đã có dấu tiếng Việt).
  7. `HasNonEmptySelectionSession`: truy vấn `!range.IsEmpty(ec)` qua `TF_ES_SYNC | TF_ES_READ`.
  8. `PeekContextBeforeCaretSession`: đọc lùi tối đa 48 UTF-16 units trước con trỏ lấy 1–2 từ ngữ cảnh cho TSF Lookback (`fix for`, `check docs`, `gửi mail`).
  9. `GetSelectedTextSession`: đọc trực tiếp vùng chọn TSF cho nhánh 1 Selection Proofread (không đụng clipboard).
  10. `ReplaceSelectedTextSession`: ghi đè trực tiếp kết quả đã sửa lên `ITfRange` của vùng chọn.

---

## 4. Định danh GUID & Giao tiếp IPC

| Thành phần | Giá trị / Định danh | Nguồn |
|---|---|---|
| COM CLSID (`CLSID_VIET_RUST_IME`) | `{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}` | [guids.rs](../crates/viet-tsf/src/guids.rs) |
| Language Profile GUID (`GUID_PROFILE_VIET_RUST_IME`) | `{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E602}` | [guids.rs](../crates/viet-tsf/src/guids.rs) |
| Display Attribute GUID (`GUID_DISPLAY_ATTR_VNKR`) | `{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E603}` | [guids.rs](../crates/viet-tsf/src/guids.rs) |
| Language Bar Item GUID (`GUID_LANGBAR_VNKR_MODE`) | `{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E604}` | [guids.rs](../crates/viet-tsf/src/guids.rs) |
| Preserved Key `Alt + Z` (`GUID_PRESERVEDKEY_ALT_Z`) | `{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E605}` | [guids.rs](../crates/viet-tsf/src/guids.rs) |
| Preserved Key ``Alt + ` `` (`GUID_PRESERVEDKEY_ALT_GRAVE`) | `{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E606}` | [guids.rs](../crates/viet-tsf/src/guids.rs) |
| `LANGID_VIETNAMESE` | `0x042A` (`vi-VN`, substitute layout `0x04090409`) | [guids.rs](../crates/viet-tsf/src/guids.rs) |
| Tray Window Class (`TRAY_WINDOW_CLASS`) | `"VNKRTrayClass"` | [guids.rs](../crates/viet-tsf/src/guids.rs) |
| Mode Sync Window Message (`WM_APP_MODE_CHANGED`) | `WM_APP + 101` (`wParam`: `1` = Vi, `0` = En) | [guids.rs](../crates/viet-tsf/src/guids.rs) |
| Tray Single-Instance Mutex | `"Local\\VNKR_TrayMutex"` | [main.rs](../crates/viet-tray/src/main.rs) |
| Config Reload Named Event | `"Local\\VNKR_ConfigReload"` | [viet-config](../crates/viet-config/src/lib.rs) |

---

## 5. Cấu hình và Registry

### 5.1 Danh sách khóa trong `%LOCALAPPDATA%\VNKR\config.toml`

| Khóa | Kiểu | Mặc định | Ý nghĩa |
|---|---|---|---|
| `enabled` | `bool` | `true` | Bật/tắt xử lý bộ gõ tiếng Việt |
| `input_method` | `string` | `"Telex"` | Kiểu gõ tiếng Việt: `"Telex"` hoặc `"Vni"` |
| `auto_switch` | `bool` | `true` | Tự động chuyển sang English khi gõ từ 2 từ tiếng Anh liên tiếp |
| `pause_auto_secs` | `u64` | `5` | Số giây tạm dừng auto-switch sau khi tự đổi chế độ hoặc bấm Undo |
| `modern_orthography` | `bool` | `false` | `false`: đặt dấu kiểu cũ (`hòa`, `thúy`); `true`: kiểu mới (`hoà`, `thuý`) |
| `spell_check` | `bool` | `true` | Kiểm tra hợp lệ âm vị học tiếng Việt |
| `restore_on_invalid` | `bool` | `true` | Trả về phím gốc nếu âm tiết không hợp lệ |
| `typo_repair` | `bool` | `true` | Sửa lỗi gõ nhanh Mức 2 (`trườgn`, `viecj`) |
| `teencode` | `bool` | `true` | Cho phép từ Teencode (`ziệc`, `zậy`, `đc`, `dzô`...) |
| `w_to_u_horn` | `bool` | `true` | Nhấn `w` đứng đầu từ chuyển thành `ư` |
| `toggle_hotkey` | `string` | `"CtrlShift"` | Phím tắt chuyển Anh/Việt: `"CtrlShift"`, `"AltZ"`, `"AltGrave"` |
| `auto_start` | `bool` | `true` | Khởi động `vnkr-tray.exe` cùng Windows |
| `diagnostic_log` | `bool` | `false` | Ghi log chẩn đoán cục bộ tại `%LOCALAPPDATA%\VNKR\diagnostic.log` (`MAX_LOG_BYTES = 1_048_576`) |
| `show_underline` | `bool` | `false` | `false`: ẩn nét gạch dưới khi đang gõ; `true`: hiện gạch dưới TSF chuẩn |
| `auto_check_update` | `bool` | `true` | Tự kiểm tra bản cập nhật mới từ GitHub Releases và hỏi qua thông báo Windows 11 |
| `smart_predict` | `bool` | `false` | Bật đoán từ & sửa lỗi theo ngữ cảnh câu tiếng Việt và từ điển Anh/Tech |
| `skipped_version` | `string` | `""` | Phiên bản GitHub Release người dùng chọn bỏ qua thông báo cập nhật |
| `[per_app]` | `Table<exe, Vi\|En>` | `{}` | Ghi nhớ ngôn ngữ theo tên `.exe` (vd `code.exe = "En"`) |
| `[per_site]` | `Table<host, Vi\|En>` | `{}` | Ghi nhớ ngôn ngữ theo tên miền trình duyệt (vd `github.com = "En"`) |
| `[macros]` | `Table<key, value>` | `{}` | Bảng từ gõ tắt (hỗ trợ đa dòng `\n` và đường dẫn Windows) |

### 5.2 Tệp cài đặt & Khóa Registry
- **Thư mục cài đặt (`C:\Program Files\VNKR\`):** `vnkr_tsf_1_9_1.dll`, `vnkr-tray.exe`, `VNKR-Uninstall.exe`, `logo.ico`.
- **Registry:**
  - `HKLM\SOFTWARE\Classes\CLSID\{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}\InProcServer32` → `C:\Program Files\VNKR\vnkr_tsf_1_9_1.dll` (`ThreadingModel = Apartment`).
  - `HKLM\SOFTWARE\Microsoft\CTF\TIP\{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}` → LanguageProfile `0x0000042A` (`{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E602}`) và các TSF categories.
  - `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\VNKR` → metadata cài đặt và gỡ cài đặt trong Settings Windows.
  - `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (`VNKR`) → tự khởi động khay hệ thống khi bật `auto_start`.

---

## 6. Build, Kiểm thử & Checksum bản `1.9.1`

```powershell
. .\scripts\env.ps1
cargo test --workspace --release
cargo clippy --workspace --all-targets -- -D warnings
cargo test --release -p viet-engine --test bench_15_criteria -- --nocapture
.\scripts\build-installer.ps1
```

- **Kết quả kiểm thử (`1.9.1`):** `127 passed; 0 failed` (`viet-config`: 27, `viet-engine` unit: 28, `bench_15_criteria`: 1, `cc_review_qa`: 2, `corpus_en_vi`: 5, `heavy_qa`: 6, `v1_5_1_torture`: 9, `v1_5_regressions`: 6, `v1_7_smart_predict`: 4, `v1_8_vni_and_predict`: 3, `v1_9_adversarial`: 7, `v1_9_master_suite`: 5, `viet-setup`: 4, `viet-tray`: 8, `viet-tsf`: 12); `clippy -D warnings` sạch (`0` lỗi).
- **Bảo mật & giới hạn đọc cấu hình:** `MAX_CONFIG_BYTES = 262_144` (256 KB), `sha256_hex` FIPS 180-4 bắt buộc đối chiếu `SHA256SUMS.txt` khi tự cập nhật qua WinHTTP (TLS 1.2/1.3, tải vào `%LOCALAPPDATA%\VNKR\updates`), `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`.

| Tệp (`1.9.1`) | Kích thước | SHA256 |
|---|---|---|
| `dist\VNKR-Setup.exe` | `2,482,176 bytes` (`2.37 MB`) | `CEFA3527066AE003E5B15318CF1E6D7DA0A9ACD84CFEB1AC6F2A776053E57BCD` |
| `vnkr_tsf_1_9_1.dll` | `758,784 bytes` | `ACAA65D84057C821A45BB936170E2ACA1C32EE140D89CA81B84BF4E0381070E1` |
| `vnkr-tray.exe` | `926,720 bytes` | `040F1DAC0A91CE8F2CBB0776DCD9F0F5991C0EE8183DD5D6C5F8D8D197B22926` |

---

## 7. Lịch sử phiên bản

- **1.9.1:** Sửa lỗi mất VNKR khỏi `Win + Space` và không chuyển được sang tiếng Việt trên Windows 11: bổ sung `viet-tray/src/tip_profile.rs` và cập nhật `viet-setup/src/ops.rs` ghi bền vững vào `WinUserLanguageList` (`vi`, gỡ `042A:0000042A`, giữ nguyên ngôn ngữ hiển thị Windows) + `Set-WinDefaultInputMethodOverride` + `ITfInputProcessorProfileMgr::ActivateProfile`; click trái icon khay đổi nhanh `V ↔ E` (click đúp mở Cài đặt), thêm menu `Chuyển sang Tiếng Việt (V) / English (E)` và `Kích hoạt bàn phím VNKR (vi-VN)`; đồng bộ `default_mode` khi `reload_config_if_needed` trong `viet-tsf` và bổ sung `` '`' `` vào `starts_token`.
- **1.9.0:** Mặc định khởi tạo `Vi`, từ điển FST song ngữ 5,069 từ Anh/IT + bigram giải nhập nhằng, TSF Lookback, Bôi đen sửa chính tả (`Ctrl + Alt + V`) với pipeline clipboard 6 tầng bảo toàn `CF_HTML`, `learned_whitelist.toml`, bộ test đối kháng & master suite.

- **1.8.0:** Thêm kiểu gõ **VNI** (`InputMethod::Vni`, `1–5/0/6/7/8/9`, hoàn nguyên gõ lặp số, IT Shield & lùi sửa dấu VNI) + nút chọn **Telex | VNI** trong Cài đặt; sửa lỗi `OnCompositionTerminated` trong `viet-tsf` làm mất ngữ cảnh `recent_words` khi `smart_predict` bật; nâng cấp sửa lỗi gõ nhanh (`cias` → `cái`, tự thêm dấu thanh vần khép `khăc` → `khắc`, `đươc` → `được`), mở rộng từ điển/bigram & ưu tiên khoảng cách phím QWERTY (`điểm yêu` → `điểm yếu`, `gõi` → `gõ`, `phỉa` → `phải`); bổ sung giấy phép MIT (`LICENSE`) và GitHub Actions CI (`.github/workflows/ci.yml`) sẵn sàng cho SignPath Foundation.
- **1.7.1:** Chặn mũ `â/ê/ô` và nét gạch `đ` nhảy qua phụ âm không phải tiếng Việt (`everyone` không bị biến thành `êvêryon`, `decide`/`download` giữ nguyên từ khi gõ trực tiếp); sửa gõ nhanh lặp 3 nguyên âm và đảo cặp nguyên âm (`raaast` → `rất`, `khooong` → `không`, `haocwj` → `hoặc`); mở rộng `smart_predict` (`viếc` → `viết`, từ điển/bigram VN + Anh); thêm tùy chọn bỏ qua phiên bản cập nhật (`skipped_version`); siết `replay_key` giữ nguyên trạng thái `Ctrl` khi đang giữ phím trên `Ctrl+A`.
- **1.6.6:** Sửa triệt để lỗi `Ctrl+A` + phím tắt/điều hướng trong `viet-tsf` (tránh commit sớm trong `OnTestKeyDown` trên phím modifier, giữ `Ctrl+<key>`/`Delete`/`Enter`/điều hướng để commit đồng bộ trong `OnKeyDown` rồi phát lại phím, thêm cờ `suppress_recompose` ngăn tái dựng từ cũ sau thao tác xóa/cắt); bổ sung kiểm tra cập nhật tự động từ GitHub Releases qua WinHTTP kèm thông báo Windows 11 và hỏi xác nhận trước khi tải cài.
- **1.6.5:** Sửa lỗi nhấn `Enter` khi đang gõ dở chưa bấm `Space` trên Zalo/Electron/Chromium làm xuống dòng hoặc nhảy con trỏ về đầu đoạn (`OnTestKeyDown` giữ `VK_RETURN`, commit đồng bộ xong phát lại `SendInput`, bỏ qua `SetText`/`set_caret_at_end` thừa khi chuỗi trong composition đã khớp).
- **1.6.3:** Sửa lỗi nhấn `Ctrl+A` rồi `Backspace`/`Delete` khi chưa bấm `Space` chỉ xóa 1 ký tự cuối; thêm `HasNonEmptySelectionSession`, sửa cờ `RequestEditSession` và bảo toàn vùng chọn khi kết thúc composition.
- **1.6.2:** Tinh giản giao diện Win32 Cài đặt và Bộ cài; thêm tùy chọn `Hiện gạch dưới khi đang gõ` (`show_underline`, mặc định `false`).
- **1.6.1:** Đổi tên chính thức sang **VNKR** (`CLSID` độc lập), dọn bản `VietRustIME` cũ, bỏ gạch dưới mặc định qua `ITfDisplayAttributeProvider`, thêm lùi sửa dấu từ đã chốt (`sữa + r → sửa`), cân đối icon `V`/`E` cho Tray & Language Bar.
- **1.5.2 / 1.5.1 / 1.5.0:** Chuyển DLL theo tên phiên bản, dựng lại lõi Rust thuần, sửa `Ctrl+Shift` qua `OnTestKeyUp`, hoàn thiện IT/Code Shield và UI Win32 `PerMonitorV2`.
