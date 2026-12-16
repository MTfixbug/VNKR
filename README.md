<div align="center">
  <img src="assets/logo.png" width="128" alt="VNKR" />
  <h1>VNKR — Vietnam Keyboard Rust</h1>
  <p>Bộ gõ tiếng Việt Telex (Unicode) bản địa cho Windows 11 (x64), kiến trúc TSF COM In-Process Server viết bằng Rust.</p>
  <p><strong>Phiên bản hiện tại:</strong> <code>1.6.3</code> &nbsp;·&nbsp; <strong>Tác giả:</strong> Phùng Tấn Phúc</p>
</div>

---

## Mục lục
- [1. Tổng quan kỹ thuật](#1-tổng-quan-kỹ-thuật)
- [2. Toàn bộ tính năng](#2-toàn-bộ-tính-năng)
  - [2.1 Lõi gõ Telex & Âm vị học tiếng Việt](#21-lõi-gõ-telex--âm-vị-học-tiếng-việt)
  - [2.2 Sửa lỗi gõ nhanh Mức 2 & Lùi lại sửa dấu từ đã chốt](#22-sửa-lỗi-gõ-nhanh-mức-2--lùi-lại-sửa-dấu-từ-đã-chốt)
  - [2.3 Bảo vệ tiếng Anh, IT/Code Shield & Tự chuyển ngôn ngữ](#23-bảo-vệ-tiếng-anh-itcode-shield--tự-chuyển-ngôn-ngữ)
  - [2.4 Teencode, Macro, Ngữ cảnh App/Web & Bảo mật](#24-teencode-macro-ngữ-cảnh-appweb--bảo-mật)
  - [2.5 Xử lý TSF, Vùng chọn (Ctrl+A), Gạch dưới & Phím tắt](#25-xử-lý-tsf-vùng-chọn-ctrla-gạch-dưới--phím-tắt)
  - [2.6 Giao diện Win32, Khay hệ thống & Bộ cài đơn tệp](#26-giao-diện-win32-khay-hệ-thống--bộ-cài-đơn-tệp)
- [3. Cấu trúc mã nguồn (Repository Structure)](#3-cấu-trúc-mã-nguồn-repository-structure)
- [4. Kiến trúc hệ thống & Luồng xử lý](#4-kiến-trúc-hệ-thống--luồng-xử-lý)
  - [4.1 Sơ đồ luồng dữ liệu](#41-sơ-đồ-luồng-dữ-liệu)
  - [4.2 Giao diện COM/TSF & Edit Sessions](#42-giao-diện-comtsf--edit-sessions)
  - [4.3 Định danh GUID & Giao tiếp IPC](#43-định-danh-guid--giao-tiếp-ipc)
- [5. Cấu hình, Tệp cài đặt & Registry](#5-cấu-hình-tệp-cài-đặt--registry)
  - [5.1 Tham số trong config.toml](#51-tham-số-trong-configtoml)
  - [5.2 Đường dẫn trên Windows & Registry](#52-đường-dẫn-trên-windows--registry)
- [6. Build, Kiểm thử, Đóng gói & Chỉ số thực tế](#6-build-kiểm-thử-đóng-gói--chỉ-số-thực-tế)
- [7. Giới hạn hiện tại & Lịch sử phiên bản](#7-giới-hạn-hiện-tại--lịch-sử-phiên-bản)

---

## 1. Tổng quan kỹ thuật

**VNKR** (*Vietnam Keyboard Rust*, tiền thân `VietRustIME`) là bộ gõ tiếng Việt viết hoàn toàn bằng **Rust** (`edition = 2021`, target `x86_64-pc-windows-gnu` liên kết tĩnh không phụ thuộc runtime `.NET` hay MinGW DLL), giao tiếp trực tiếp với Windows 11 qua **Text Services Framework (TSF)**.

- **Tách lớp rõ ràng:** Lõi xử lý ngôn ngữ (`viet-engine`, `#![forbid(unsafe_code)]`) và cấu hình (`viet-config`, thuần `std`) hoàn toàn độc lập với lớp Win32/COM (`viet-tsf`, `viet-tray`, `viet-setup`).
- **Tích hợp hệ thống gốc:** Đăng ký dưới dạng TSF Text Input Processor (`InProcServer32`, `Apartment` threading) kèm quyền `AppContainer` (`*S-1-15-2-1`) để hoạt động xuyên suốt trong ứng dụng Win32, trình duyệt Chromium/Firefox, Electron, UWP, Windows Terminal và tiến trình chạy quyền Administrator.
- **Chỉ số đo thực tế bản `1.6.3` (Windows 11 x64):**
  - `cargo test --workspace --release`: **79 / 79 test đạt**, 0 panic.
  - `cargo clippy --workspace --all-targets -- -D warnings`: **0 cảnh báo**.
  - Thông lượng engine (`bench_15_criteria`, release): **2,638,188 phím/giây**, độ trễ p50 **0.300 µs**, p95 **0.800 µs**, p99 **1.300 µs**.
  - Tiến trình nền `vnkr-tray.exe`: **1.70 MB Private** (`11.18 MB` Working Set).
  - Bộ cài đơn tệp [dist/VNKR-Setup.exe](dist/VNKR-Setup.exe): **1,875,968 bytes** (`1.79 MB`).

---

## 2. Toàn bộ tính năng

### 2.1 Lõi gõ Telex & Âm vị học tiếng Việt
- **Kiểu gõ Telex chuẩn & gõ tự do (Free-order Telex):**
  - Biến đổi nguyên âm và phụ âm: `aa → â`, `aw → ă`, `ee → ê`, `oo → ô`, `ow → ơ`, `uw → ư`, `dd → đ`.
  - Dấu thanh: `s` (sắc), `f` (huyền), `r` (hỏi), `x` (ngã), `j` (nặng), `z` (xóa dấu).
  - Bỏ dấu không phụ thuộc vị trí trong từ (`truongwf` → `trường`, `tieengs` → `tiếng`).
  - Nhấn lặp phím chức năng để hoàn nguyên ký tự ASCII gốc (`aas` / `aaa` → `aa...`, `dds` / `ddd` → `dd...`).
  - Bảo toàn trạng thái chữ hoa thường từng ký tự (`Vieetj` → `Việt`, `TRUONGWF` → `TRƯỜNG`).
- **Quy tắc đặt dấu & biến thể chữ `w`:**
  - Hỗ trợ cả hai chuẩn đặt dấu qua khóa `modern_orthography`: kiểu truyền thống (`hòa`, `thúy`, `false`) và kiểu mới (`hoà`, `thuý`, `true`).
  - Xử lý chính xác tổ hợp âm đầu `qu-`, `gi-`, nguyên âm đôi và nguyên âm ba.
  - Tùy chọn `w_to_u_horn`: chuyển `w` đứng đầu thành `ư` (mặc định bật; có thể tắt nếu hay gõ từ tiếng Anh bắt đầu bằng `w`).
- **Chuẩn hóa hàng phím số `1–0` & dấu câu QWERTY:**
  - Khi đăng ký profile `0x042A`, `register.rs` ánh xạ layout sang US QWERTY (`0x04090409`) và `service.rs` dịch phím bằng `ToUnicodeEx(..., us_qwerty_hkl())` kết hợp `is_legacy_vi_layout_active()`, giữ nguyên `1234567890` và các phím dấu câu kể cả khi đang bật chế độ gõ tiếng Việt.
- **Kiểm tra âm vị học & hoàn nguyên từ sai chính tả:**
  - `phonology.rs` phân tích cấu trúc âm tiết (`onset`, `glide`, `nucleus`, `coda`, `tone`) để kiểm tra hợp lệ tiếng Việt (`spell_check`).
  - Khi `restore_on_invalid = true`, từ không hợp lệ tiếng Việt tự trả về chuỗi phím ASCII gốc lúc kết thúc từ.

### 2.2 Sửa lỗi gõ nhanh Mức 2 & Lùi lại sửa dấu từ đã chốt
- **Sửa lỗi gõ nhanh Mức 2 (`typo_repair`):**
  - `typo.rs` phát hiện và chỉnh lỗi hoán vị phụ âm cuối/dấu thanh phổ biến khi gõ tốc độ cao (`ng`/`nh`/`ch` bị đảo thành `gn`/`hn`/`hc` như `trườgn` → `trường`, `miếgn` → `miếng`) và trường hợp thiếu mũ `ê` trong cụm `ie` có dấu thanh/âm cuối (`viecj` → `việc`, `ddiemr` → `điểm`).
  - Chỉ áp dụng cho âm tiết tiếng Việt hợp lệ sau sửa, không động vào từ tiếng Anh hợp lệ.
- **Lùi lại sửa dấu từ đã chốt (`try_recompose_word`):**
  - Khi người dùng đã bấm `Space` làm chốt từ (ví dụ gõ nhầm thành `sữa`), sau đó bấm `Backspace` quay lại sát cuối từ rồi nhấn phím dấu/mũ (`s`, `f`, `r`, `x`, `j`, `z`, `w`, `a`, `e`, `o`, `d`), TSF thực hiện `PeekWordBeforeCaretSession` đọc ngược từ trước con trỏ, tái dựng chuỗi Telex nguồn qua `reconstruct_telex_from_unicode`, ghép phím mới và thay thế tại chỗ qua `RecomposeBeforeCaretSession` (ví dụ `sữa` + `r` → `sửa` thay vì thành `sữar`).
- **Hoàn nguyên nhanh bằng `Esc`:**
  - Nhấn `Esc` khi từ chưa commit (`escape_restore`) trả ngay toàn bộ từ đang gõ về đúng các phím ASCII thô đã gõ.

### 2.3 Bảo vệ tiếng Anh, IT/Code Shield & Tự chuyển ngôn ngữ
- **IT/Code Shield (`shield.rs`):**
  - Nhận diện các ký tự cấu trúc lập trình (`/` `\` `~` `@` `-` `.` `_` `$` `#`) và token kỹ thuật (đường dẫn file/URL, cờ CLI `--flag`, biến môi trường `$PATH`, `snake_case`, `camelCase`, dotfile `.env`, chuỗi số/hex) để khóa từ ở trạng thái `WordState::ItProtected` không bị biến đổi dấu.
  - Danh sách từ khóa công nghệ, từ tiếng Anh thông dụng và bộ nhận diện cụm phụ âm/nguyên âm tiếng Anh (`has_english_cluster`, từ lặp phụ âm cuối hoặc lặp `s`) được bảo vệ nguyên vẹn ngay cả khi đang ở chế độ `Vi`.
- **Tự động chuyển Anh ↔ Việt thông minh (`auto_switch` + `pause_auto_secs`):**
  - Theo dõi số từ tiếng Anh gõ liên tiếp (`consecutive_en_words`): chỉ tự động chuyển chế độ sang `En` khi phát hiện từ **2 từ tiếng Anh liên tiếp** trở lên (tránh lỡ gõ 1 từ mượn/sai dấu mà bị bật sang chế độ Anh).
  - Tự động tạm dừng cơ chế auto-switch trong `pause_auto_secs` giây (mặc định `5` giây) sau khi người dùng chủ động chuyển chế độ bằng tay hoặc bấm `Backspace` hoàn tác.

### 2.4 Teencode, Macro, Ngữ cảnh App/Web & Bảo mật
- **Hỗ trợ Teencode (`teencode`):**
  - Cho phép các dạng viết quen thuộc như `ziệc`, `zậy`, `dzô`, `đc`, `ko`, `thík`, `gòy`... đi qua kiểm tra ngữ âm tiếng Việt mà không làm hỏng từ tiếng Anh thông thường.
- **Gõ tắt / Macro (`[macros]`):**
  - Định nghĩa dạng `phím_tắt = giá_trị` (hỗ trợ giá trị nhiều dòng với `\n`, giữ đúng dấu `\` của đường dẫn Windows qua `format.rs`).
  - Tự động bung macro khi kết thúc từ.
- **Nhớ ngôn ngữ theo Ứng dụng & Website (`[per_app]`, `[per_site]`):**
  - Khi đổi focus cửa sổ (`OnSetFocus`), `context.rs` lấy tên tiến trình hiện tại (`current_process_exe`, vd `code.exe`, `cmd.exe`) và trích xuất tên miền từ tiêu đề trình duyệt (`extract_browser_site_hint` cho Chrome, Edge, Firefox, Brave, Vivaldi, Opera — ưu tiên quy tắc theo site trước app).
- **Bảo vệ ô mật khẩu & Diagnostic Log:**
  - `is_password_or_disabled_context` kiểm tra cờ Win32 `ES_PASSWORD` (`0x0020`) và các compartment TSF (`GUID_COMPARTMENT_KEYBOARD_DISABLED`, `GUID_COMPARTMENT_EMPTYCONTEXT`); tại ô mật khẩu hoặc ngữ cảnh vô hiệu, engine tự reset và bỏ qua mọi xử lý phím, không bao giờ đọc text hay ghi log.
  - `DiagnosticLogger` (`diagnostic_log`, mặc định tắt) ghi sự kiện cục bộ tại `%LOCALAPPDATA%\VNKR\diagnostic.log` và tự xoay file khi vượt quá `1 MB` (`MAX_LOG_BYTES = 1_048_576`).

### 2.5 Xử lý TSF, Vùng chọn (Ctrl+A), Gạch dưới & Phím tắt
- **Bảo vệ vùng chọn khi nhấn `Ctrl+A` / bôi đen (`HasNonEmptySelectionSession`):**
  - Khi người dùng đang gõ dở từ (chưa bấm `Space`) rồi dùng `Ctrl+A`, `Shift + mũi tên` hoặc chuột để bôi đen toàn bộ hoặc một phần văn bản, `HasNonEmptySelectionSession` kiểm tra `!range.IsEmpty(ec)` trước khi quyết định ăn phím.
  - Nếu đang có vùng chọn và nhấn `Backspace` (hoặc gõ đè ký tự mới), `abandon_composition_preserving_selection` reset buffer engine và kết thúc composition qua `EndCompositionSession` mà **không** gọi `set_caret_at_end`, trả `Backspace` về cho ứng dụng xóa toàn bộ vùng đang chọn thay vì chỉ xóa 1 ký tự cuối.
  - `request_edit_sync` tách biệt khóa `TF_ES_SYNC` và chỉ fallback sang `TF_ES_ASYNCDONTCARE` khi cần, không gộp chung hai cờ vào một lần `RequestEditSession`.
- **Ẩn/hiện nét gạch dưới khi đang gõ (`show_underline`):**
  - Mặc định `show_underline = false`: áp dụng thuộc tính hiển thị `GUID_DISPLAY_ATTR_VNKR` từ `ITfDisplayAttributeProvider` với `lsStyle = TF_LS_NONE` để chữ đang ghép không bị gạch chân.
  - Khi người dùng tích chọn `Hiện gạch dưới khi đang gõ` trong mục `Nâng cao ▾` (`show_underline = true`), `service.rs` truyền `atom = 0` để dùng nét gạch dưới TSF chuẩn.
- **Phím tắt chuyển Anh ↔ Việt (`toggle_hotkey`):**
  - `Ctrl + Shift` (`CtrlShift`, mặc định): theo dõi qua `HotkeyTracker` trong `OnTestKeyDown` / `OnTestKeyUp`, chỉ kích hoạt khi bấm và nhả sạch `Ctrl + Shift` (không kích hoạt nhầm với `Ctrl+Shift+C`, `Ctrl+Shift+V`, `Ctrl+Shift+Esc` hay tổ hợp có `Alt`/`Win`).
  - `Alt + Z` (`AltZ`) hoặc ``Alt + ` `` (`AltGrave`): cấu hình qua thanh chọn 3 nấc trong Cài đặt.
  - `Win + Space`: phím hệ thống Windows để chọn bộ gõ **VNKR** (`vi-VN`).

### 2.6 Giao diện Win32, Khay hệ thống & Bộ cài đơn tệp
- **Khay hệ thống & Language Bar (`vnkr-tray.exe` + `langbar.rs`):**
  - Vẽ icon vuông bo góc `V` / `E` sắc nét bằng GDI DIB section (`BADGE_VI_ICON` / `BADGE_EN_ICON` và `VnkrLangBarButton`), tự đồng bộ khi đổi chế độ qua thông điệp `WM_APP_MODE_CHANGED` (`WM_APP + 101`).
  - Double-click hoặc menu chuột phải vào icon khay hệ thống để mở **Cài đặt**, mở thư mục cấu hình hoặc thoát tray.
  - Đảm bảo chạy đơn thể qua Mutex `Local\VNKR_TrayMutex` và đồng bộ nóng cấu hình qua Named Event `Local\VNKR_ConfigReload`.
- **Cửa sổ Cài đặt Win32 thuần (`settings_ui.rs`):**
  - Hỗ trợ `PerMonitorV2` DPI scaling, layout Win32 thuần gọn nhẹ:
    - **Chế độ Thu gọn:** 4 tùy chọn cơ bản (`Bật bộ gõ`, `Bảo vệ tiếng Anh / Tự chuyển`, `Sửa lỗi gõ nhanh`, `Đặt dấu kiểu mới`) và thanh chọn phím tắt 3 nấc (`Ctrl + Shift` / `Alt + Z` / ``Alt + ` ``).
    - **Chế độ Mở rộng (`Nâng cao ▾`):** thêm `Khởi động cùng Windows` (`HKCU\...\Run\VNKR`), `Gõ w đứng đầu ra ư`, `Hỗ trợ Teencode`, `Kiểm tra chính tả tiếng Việt`, `Trả phím gốc nếu sai chính tả`, `Ghi log chẩn đoán`, `Hiện gạch dưới khi đang gõ`, ô chỉnh sửa **Gõ tắt / Macro**, **Nhớ theo App**, **Nhớ theo Web** và nút mở thư mục cấu hình.
- **Bộ cài đơn tệp (`VNKR-Setup.exe`):**
  - Nhúng trực tiếp `viet_tsf.dll`, `viet-tray.exe` và `assets/logo.ico` lúc compile (`viet-setup/build.rs` sinh `OUT_DIR/payloads.rs`) cùng manifest yêu cầu quyền Administrator (`requireAdministrator`).
  - Hỗ trợ cả giao diện đồ họa Win32 (`Cài đặt`, `Gỡ cài đặt`, checkbox dừng bộ gõ xung đột) lẫn dòng lệnh không giao diện (`--install`, `--uninstall`, `--silent`).
  - Ghi DLL TSF theo tên kèm phiên bản (`vnkr_tsf_1_6_3.dll`) và dùng cơ chế đổi tên tạm + `MoveFileExW(..., MOVEFILE_DELAY_UNTIL_REBOOT)` để cập nhật/gỡ sạch ngay cả khi một ứng dụng khác đang khóa DLL cũ.
  - Tự động dọn tàn dư `VietRustIME` phiên bản cũ và chuyển `config.toml` sang thư mục `VNKR`.

---

## 3. Cấu trúc mã nguồn (Repository Structure)

```text
VietRustIME/
├── Cargo.toml                         # Cấu hình workspace 5 crate + profile release (opt-level=3, thin LTO, strip symbols)
├── Cargo.lock                         # Khóa phiên bản phụ thuộc (windows 0.58, ...)
├── README.md                          # Tài liệu kỹ thuật đầy đủ của dự án
├── .cargo/config.toml                 # Cấu hình target mặc định (x86_64-pc-windows-gnu)
├── assets/
│   ├── logo.ico                       # Icon nhúng vào DLL/EXE
│   ├── logo.png / logo.jpg            # Logo gốc VNKR
├── scripts/
│   ├── env.ps1                        # Nạp biến môi trường RUSTUP_HOME, CARGO_HOME, PATH (Rust + w64devkit)
│   ├── build-installer.ps1            # Build release viet-tsf, viet-tray, viet-setup -> dist\VNKR-Setup.exe + kiểm tra DLL imports
│   ├── install.ps1                    # Script hỗ trợ cài đặt phát triển
│   └── uninstall.ps1                  # Script hỗ trợ gỡ cài đặt phát triển
├── docs/
│   ├── SPEC.md                        # Đặc tả kiến trúc ban đầu
│   ├── references/                    # Mã nguồn tham chiếu (GoNhanh, Bamboo, Vikey DECISIONS)
│   └── tasks/                         # Hồ sơ audit & QA qua các mốc phát triển
├── dist/
│   └── VNKR-Setup.exe                 # Bộ cài đơn tệp đầu ra (generated bởi build-installer.ps1)
└── crates/
    ├── viet-engine/                   # [Pure Rust, #![forbid(unsafe_code)]] Lõi xử lý Telex & ngôn ngữ
    │   ├── Cargo.toml
    │   ├── src/
    │   │   ├── lib.rs                 # TelexEngine state machine, macro, auto-switch, try_recompose_word
    │   │   ├── telex.rs               # Biến đổi Telex, TelexOptions, reconstruct_telex_from_unicode
    │   │   ├── phonology.rs           # Phân tích âm tiết tiếng Việt, tone index, hợp lệ hóa & Teencode
    │   │   ├── typo.rs                # Sửa lỗi gõ nhanh Mức 2 (repair_fast_typo)
    │   │   └── shield.rs              # IT/Code Shield & từ điển nhận diện tiếng Anh
    │   └── tests/
    │       ├── bench_15_criteria.rs   # Benchmark hiệu năng thực tế & độ chính xác lõi
    │       ├── cc_review_qa.rs        # Test hồi quy EN mode, qu/gi, biên nguyên âm
    │       ├── corpus_en_vi.rs        # Corpus >200 âm tiết Việt, >150 thuật ngữ Anh/IT, fuzz 100k phím
    │       ├── heavy_qa.rs            # Test Backspace, Teencode, IT Shield, fuzz 50k phím
    │       ├── v1_5_1_torture.rs      # Test chữ hoa, từ nối gạch ngang, lặp phụ âm tiếng Anh
    │       └── v1_5_regressions.rs    # Test hàng phím số QWERTY, `as -> á`, free-order Telex
    ├── viet-config/                   # [Pure std] Quản lý cấu hình & log chẩn đoán
    │   ├── Cargo.toml
    │   └── src/
    │       └── lib.rs                 # AppConfig, ConfigLang, ToggleHotkey, TOML parser/writer nguyên tử, ConfigWatcher, DiagnosticLogger
    ├── viet-tsf/                      # [cdylib COM DLL] Cầu nối Windows 11 Text Services Framework
    │   ├── Cargo.toml
    │   └── src/
    │       ├── lib.rs                 # Entry point DllMain, DllGetClassObject, DllCanUnloadNow, DllRegisterServer/UnregisterServer
    │       ├── factory.rs             # COM IClassFactory (VietClassFactory)
    │       ├── guids.rs               # CLSID, Profile GUID, DisplayAttr GUID, LangBar GUID, LANGID, WM_APP_MODE_CHANGED
    │       ├── register.rs            # Ghi/xóa HKLM CLSID, RegisterProfile (US QWERTY layout), TSF categories
    │       ├── service.rs             # VietTextService, HotkeyTracker, ITfKeyEventSink, ITfCompositionSink, ITfThreadMgrEventSink
    │       ├── edit.rs                # 7 lớp ITfEditSession thao tác văn bản & selection trong TSF
    │       ├── display_attr.rs        # ITfDisplayAttributeProvider & TF_LS_NONE (ẩn gạch dưới)
    │       ├── langbar.rs             # ITfLangBarItemButton vẽ icon V/E trên thanh ngôn ngữ Windows
    │       └── context.rs             # Lấy tên .exe, domain trình duyệt, kiểm tra password/disabled, đọc Event config
    ├── viet-tray/                     # [Win32 GUI EXE] Ứng dụng khay hệ thống & Cài đặt
    │   ├── Cargo.toml
    │   ├── build.rs                   # Biên dịch resource (.rc + manifest PerMonitorV2) qua windres
    │   ├── viet-tray.rc / .manifest
    │   └── src/
    │       ├── main.rs                # System Tray icon V/E, menu, Named Mutex, ConfigReload Event
    │       ├── settings_ui.rs         # Cửa sổ Cài đặt Win32 thuần (Thu gọn / Mở rộng, Owner-Draw)
    │       ├── autostart.rs           # Đồng bộ khóa HKCU\...\Run\VNKR
    │       └── format.rs              # Parse/format multiline Macros, Per-App, Per-Site
    └── viet-setup/                    # [Win32 GUI/CLI EXE] Bộ cài & gỡ cài đặt đơn tệp (UAC)
        ├── Cargo.toml
        ├── build.rs                   # Nhúng target/release/viet_tsf.dll, viet-tray.exe, logo.ico + UAC manifest
        ├── viet-setup.rc / .manifest
        └── src/
            ├── lib.rs                 # Re-export module ops phục vụ test tích hợp
            ├── ops.rs                 # Logic install/uninstall, UWP ACL (icacls), regsvr32, xử lý file đang khóa, dọn bản cũ
            └── main.rs                # Giao diện Win32 bộ cài & bộ phân tích tham số CLI
```

---

## 4. Kiến trúc hệ thống & Luồng xử lý

### 4.1 Sơ đồ luồng dữ liệu

```mermaid
flowchart TD
    UserKey["Phím bấm người dùng trên Windows 11"] --> TSF["viet-tsf: VietTextService (ITfKeyEventSink)"]
    TSF --> Guard{"Ô mật khẩu / Disabled\nhoặc Phím nóng?"}
    Guard -- "Mật khẩu" --> ResetPass["Reset engine, trả FALSE cho app"]
    Guard -- "Ctrl+Shift / Alt+Z / Alt+`" --> Toggle["Đổi chế độ Vi <-> En"]
    Toggle --> LangBar["VnkrLangBarButton (V/E) & Tray WM_APP_MODE_CHANGED"]
    Guard -- "Phím gõ thường / Backspace" --> SelCheck{"HasNonEmptySelectionSession\n(Ctrl+A / Bôi đen)?"}
    SelCheck -- "Có vùng chọn + Backspace" --> Abandon["abandon_composition_preserving_selection()\nTrả FALSE để app xóa cả vùng chọn"]
    SelCheck -- "Không có vùng chọn" --> Engine["viet-engine: TelexEngine\n(telex + phonology + typo + shield)"]
    Engine --> EditSess{"KeyAction"}
    EditSess -- "UpdateComposition" --> CompSess["UpdateCompositionSession\n(show_underline -> atom=0 hoặc TF_LS_NONE)"]
    EditSess -- "Commit / Recompose / Undo" --> CommitSess["Commit / Recompose / UndoLastSession"]
    Tray["vnkr-tray.exe: Settings UI"] -- "Lưu config.toml +\nSetEvent(VNKR_ConfigReload)" --> Cfg["viet-config: AppConfig\n(%LOCALAPPDATA%\\VNKR\\config.toml)"]
    Cfg -- "ConfigWatcher + Event check" --> TSF
```

### 4.2 Giao diện COM/TSF & Edit Sessions
- **COM Interfaces trong `viet-tsf`:**
  - `VietClassFactory`: `IClassFactory` (`CreateInstance`, `LockServer`).
  - `VietTextService`: `ITfTextInputProcessor`, `ITfTextInputProcessorEx`, `ITfKeyEventSink`, `ITfCompositionSink`, `ITfThreadMgrEventSink`, `ITfDisplayAttributeProvider`.
  - `VnkrLangBarButton`: `ITfLangBarItem`, `ITfLangBarItemButton`, `ITfSource`.
  - `VnkrDisplayAttributeInfo` / `VnkrEnumDisplayAttributeInfo`: `ITfDisplayAttributeInfo`, `IEnumTfDisplayAttributeInfo`.
- **7 lớp `ITfEditSession` trong [crates/viet-tsf/src/edit.rs](crates/viet-tsf/src/edit.rs):**
  1. `UpdateCompositionSession`: khởi tạo hoặc cập nhật chuỗi đang gõ (`SetText`), gắn display attribute (`TF_LS_NONE` hoặc mặc định) và đặt con trỏ cuối từ.
  2. `CommitCompositionSession`: chốt văn bản cuối cùng vào ngữ cảnh và kết thúc composition.
  3. `EndCompositionSession`: kết thúc composition hiện tại mà không làm thay đổi vị trí vùng chọn.
  4. `UndoLastSession`: lùi thay thế ngược về văn bản gốc ngay sau khi vừa chuyển tự động hoặc chốt từ sai.
  5. `PeekWordBeforeCaretSession`: đọc lùi tối đa 16 UTF-16 code unit trước con trỏ khi có từ đứng trước dấu cách đã bị xóa lùi.
  6. `RecomposeBeforeCaretSession`: thay thế từ đã chốt trước con trỏ bằng composition mới khi tái dựng dấu (`sữa + r → sửa`).
  7. `HasNonEmptySelectionSession`: kiểm tra `!range.IsEmpty(ec)` qua phiên `TF_ES_SYNC | TF_ES_READ` để bảo vệ thao tác xóa vùng chọn (`Ctrl+A` → `Backspace`).

### 4.3 Định danh GUID & Giao tiếp IPC

| Thành phần | Giá trị / Định danh | Nguồn |
|---|---|---|
| COM CLSID (`CLSID_VIET_RUST_IME`) | `{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}` | [guids.rs](crates/viet-tsf/src/guids.rs) |
| Language Profile GUID (`GUID_PROFILE_VIET_RUST_IME`) | `{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E602}` | [guids.rs](crates/viet-tsf/src/guids.rs) |
| Display Attribute GUID (`GUID_DISPLAY_ATTR_VNKR`) | `{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E603}` | [guids.rs](crates/viet-tsf/src/guids.rs) |
| Language Bar Item GUID (`GUID_LANGBAR_VNKR_MODE`) | `{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E604}` | [guids.rs](crates/viet-tsf/src/guids.rs) |
| `LANGID_VIETNAMESE` | `0x042A` (`vi-VN`, substitute layout `0x04090409`) | [guids.rs](crates/viet-tsf/src/guids.rs) / [register.rs](crates/viet-tsf/src/register.rs) |
| Tray Window Class (`TRAY_WINDOW_CLASS`) | `"VNKRTrayClass"` | [guids.rs](crates/viet-tsf/src/guids.rs) / [main.rs](crates/viet-tray/src/main.rs) |
| Mode Sync Window Message (`WM_APP_MODE_CHANGED`) | `WM_APP + 101` (`wParam`: `1` = Vi, `0` = En) | [guids.rs](crates/viet-tsf/src/guids.rs) |
| Tray Single-Instance Mutex | `"Local\\VNKR_TrayMutex"` | [main.rs](crates/viet-tray/src/main.rs) |
| Config Reload Named Event | `"Local\\VNKR_ConfigReload"` | [viet-config/src/lib.rs](crates/viet-config/src/lib.rs) |

---

## 5. Cấu hình, Tệp cài đặt & Registry

### 5.1 Tham số trong `config.toml`
Tệp cấu hình lưu tại `%LOCALAPPDATA%\VNKR\config.toml`, ghi theo cơ chế file tạm + flush/sync + thay thế nguyên tử:

| Khóa | Kiểu | Mặc định | Ý nghĩa |
|---|---|---|---|
| `enabled` | `bool` | `true` | Bật/tắt xử lý bộ gõ tiếng Việt |
| `auto_switch` | `bool` | `true` | Tự động chuyển Anh ↔ Việt khi gõ từ 2 từ tiếng Anh liên tiếp |
| `pause_auto_secs` | `u64` | `5` | Số giây tạm dừng auto-switch sau khi người dùng tự đổi chế độ |
| `modern_orthography` | `bool` | `false` | `false`: đặt dấu kiểu cũ (`hòa`, `thúy`); `true`: kiểu mới (`hoà`, `thuý`) |
| `spell_check` | `bool` | `true` | Kiểm tra hợp lệ âm vị học tiếng Việt |
| `restore_on_invalid` | `bool` | `true` | Trả về phím gốc nếu âm tiết không hợp lệ |
| `typo_repair` | `bool` | `true` | Bật sửa lỗi gõ nhanh Mức 2 (`trườgn`, `viecj`) |
| `teencode` | `bool` | `true` | Cho phép từ Teencode (`ziệc`, `zậy`, `đc`, `dzô`...) |
| `w_to_u_horn` | `bool` | `true` | Nhấn `w` đứng đầu từ chuyển thành `ư` |
| `toggle_hotkey` | `string` | `"CtrlShift"` | Phím tắt chuyển Anh/Việt: `"CtrlShift"`, `"AltZ"`, `"AltGrave"` |
| `auto_start` | `bool` | `true` | Khởi động `vnkr-tray.exe` cùng Windows |
| `diagnostic_log` | `bool` | `false` | Ghi log chẩn đoán cục bộ (luôn bỏ qua ô mật khẩu) |
| `show_underline` | `bool` | `false` | `false`: ẩn nét gạch dưới khi đang gõ; `true`: hiện gạch dưới TSF chuẩn |
| `[per_app]` | `Table<exe, Vi\|En>` | `{}` | Ghi nhớ ngôn ngữ theo tên `.exe` (vd `code.exe = "En"`) |
| `[per_site]` | `Table<host, Vi\|En>` | `{}` | Ghi nhớ ngôn ngữ theo tên miền trình duyệt (vd `github.com = "En"`) |
| `[macros]` | `Table<key, value>` | `{}` | Bảng từ gõ tắt (hỗ trợ đa dòng và đường dẫn Windows) |

### 5.2 Đường dẫn trên Windows & Registry
- **Thư mục cài đặt (`C:\Program Files\VNKR\`):**
  - `vnkr_tsf_1_6_3.dll` — TSF In-Process COM Server DLL.
  - `vnkr-tray.exe` — Tiến trình khay hệ thống & UI Cài đặt.
  - `VNKR-Uninstall.exe` — Bản sao bộ cài để hỗ trợ gỡ từ Settings Windows.
  - `logo.ico` — Biểu tượng ứng dụng.
- **Registry hệ thống & người dùng:**
  - `HKLM\SOFTWARE\Classes\CLSID\{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}\InProcServer32` → đường dẫn DLL (`ThreadingModel = Apartment`).
  - `HKLM\SOFTWARE\Microsoft\CTF\TIP\{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}` → LanguageProfile `0x0000042A` (`{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E602}`) và các TSF Categories.
  - `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\VNKR` → thông tin hiển thị & gỡ cài đặt trong **Windows Settings → Apps → Installed apps**.
  - `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (`VNKR`) → tự khởi động khay hệ thống khi bật `auto_start`.

---

## 6. Build, Kiểm thử, Đóng gói & Chỉ số thực tế

### Lệnh phát triển & đóng gói (PowerShell)
```powershell
# 1. Nạp toolchain Rust + MinGW (w64devkit)
. .\scripts\env.ps1

# 2. Chạy toàn bộ 79 unit + integration tests (release)
cargo test --workspace --release

# 3. Kiểm tra tĩnh Clippy nghiêm ngặt
cargo clippy --workspace --all-targets -- -D warnings

# 4. Chạy benchmark thực tế của engine
cargo test --release -p viet-engine --test bench_15_criteria -- --nocapture

# 5. Build trọn bộ payloads & đóng gói bộ cài đơn tệp dist\VNKR-Setup.exe
.\scripts\build-installer.ps1
```

### Cài đặt / gỡ cài đặt không giao diện (Administrator)
```powershell
.\dist\VNKR-Setup.exe --install --silent
.\dist\VNKR-Setup.exe --uninstall --silent
```

### Kết quả kiểm thử & Checksum bản `1.6.3`
- **Tổng số test (`cargo test --workspace --release`):** `79 passed; 0 failed` (`viet-config`: 19, `viet-engine` unit: 14, `bench_15_criteria`: 1, `cc_review_qa`: 2, `corpus_en_vi`: 5, `heavy_qa`: 6, `v1_5_1_torture`: 9, `v1_5_regressions`: 6, `viet-setup`: 4, `viet-tray`: 3, `viet-tsf`: 10).
- **Độ chính xác đo từ `bench_15_criteria`:** âm tiết tiếng Việt `212/212`, Telex tự do `50/50`, sửa lỗi Mức 2 `25/25`, lùi sửa dấu `15/15`, bảo vệ tiếng Anh & IT `89/89`, Teencode `12/12`, hàng phím số & dấu câu QWERTY hợp lệ.

| Tệp (`1.6.3`) | Kích thước | SHA256 |
|---|---|---|
| `dist\VNKR-Setup.exe` | `1,875,968 bytes` (`1.79 MB`) | `7B1431D44E3A5E0947E1B1E791D61E3B1929702671ED0DE70F9BC5C09F2EE5D6` |
| `vnkr_tsf_1_6_3.dll` | `520,704 bytes` | `06340E929195B82C82E18FCA513F96CCFB2E12216C003772EA89FD7C587C3341` |
| `vnkr-tray.exe` | `563,200 bytes` | `EA6BE99C1F8DB1D7EEE6DB727DBD2C11EFDB69979040BF2FE2CBBBF1EF514C94` |

---

## 7. Giới hạn hiện tại & Lịch sử phiên bản

### Giới hạn hiện tại
- Chỉ hỗ trợ kiểu gõ **Telex** và bảng mã **Unicode** (chưa hỗ trợ VNI, TCVN3 hay VNI-Windows).
- Nhắm mục tiêu **Windows 11 (64-bit)**.
- Cần quyền Administrator 1 lần để đăng ký COM TSF DLL vào `HKLM` và `C:\Program Files\VNKR`.
- Các tệp thực thi phát hành nội bộ chưa gắn chữ ký số (Code Signing).

### Lịch sử phiên bản
- **1.6.3:** Sửa lỗi nhấn `Ctrl+A` (hoặc bôi đen vùng chọn) khi đang gõ dở từ chưa bấm `Space` rồi nhấn `Backspace`/`Delete` chỉ xóa 1 ký tự cuối; thêm `HasNonEmptySelectionSession`, sửa tách cờ `TF_ES_SYNC` / `TF_ES_ASYNCDONTCARE` và bảo toàn vùng chọn khi kết thúc composition.
- **1.6.2:** Tinh giản giao diện Win32 của Cài đặt và Bộ cài (gỡ accent bar trên cùng và các pill badge); thêm tùy chọn `Hiện gạch dưới khi đang gõ` (`show_underline`, mặc định `false`) trong mục `Nâng cao`.
- **1.6.1:** Đổi tên chính thức sang **VNKR** (`CLSID` độc lập `{A4C8E210-...}`), dọn tự động bản `VietRustIME` cũ, bỏ gạch dưới mặc định qua `ITfDisplayAttributeProvider` (`TF_LS_NONE`), thêm lùi sửa dấu từ đã chốt (`sữa + r → sửa`), vẽ icon `V`/`E` cân đối cho Tray & Language Bar, bổ sung `bench_15_criteria`.
- **1.5.2:** Chuyển sang tên DLL TSF theo phiên bản, mở rộng bộ kiểm thử gõ nhanh thực tế.
- **1.5.1 / 1.5.0:** Xây dựng lại toàn bộ lõi bằng Rust thuần, sửa `Ctrl + Shift` trên TSF (`OnTestKeyUp`), mở rộng IT/Code Shield và giao diện Win32 PerMonitorV2.
