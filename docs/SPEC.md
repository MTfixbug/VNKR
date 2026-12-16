# VietRustIME — Technical Specification (Locked v1)

## 1. Mục tiêu & Triết lý sản phẩm
- **Mục tiêu:** Xây dựng bộ gõ tiếng Việt bản địa cho **Windows 11 x64** bằng **Rust**, hoạt động trên nền tảng **Windows TSF (Text Services Framework)** dưới dạng **In-Process COM DLL (`viet_tsf.dll`)**, đi kèm trình quản lý **Win32 thuần (`viet_tray.exe`)** siêu nhẹ.
- **Triết lý:** Không chạy theo số lượng tính năng dư thừa; tập trung làm các tính năng cốt lõi **ổn định hơn, nhanh hơn, chính xác hơn** EVKey/Vikey/VietType và **không bị mất dấu / kẹt phím / dính chữ** khi gõ nhanh.
- **Nhận diện thương hiệu:** Dùng bộ logo trong `assets/logo.ico` / `assets/logo.png` (đã có chữ `"★ TẤN PHÚC ★"` bên trong logo — **không** thêm chữ `"By TanPhuc"`).

## 2. Kiến trúc tổng thể (4 Crates)

1. **`viet-engine` (pure Rust, `#![forbid(unsafe_code)]`)**
   - Không phụ thuộc Win32, không I/O, không cấp phát heap thừa trong hot path; mục tiêu độ trễ **< 1 ms/phím**.
   - **Free-order Telex (chỉ hỗ trợ Telex, không hỗ trợ VNI):**
     - Xử lý gõ dấu và phụ âm/nguyên âm biến thể sai thứ tự khi gõ nhanh (`truongwf` → `trường`, `tuongwr` → `tưởng`, `chuwngf` → `chừng`, `truowfng` → `trường`).
     - Mặc định đặt dấu kiểu cũ (`hòa, thúy`), có tùy chọn chuyển sang kiểu mới (`hoà, thuý`).
   - **Mức 2 Fast-Typing Typo & Transposition Repair:**
     - Sửa các lỗi hoán vị / trễ phím phổ biến khi gõ nhanh (`miếgn` → `miếng`, trễ phím mũ/móc/thanh điệu) dựa trên bộ kiểm tra âm vị học tiếng Việt chặt chẽ (Âm đầu + Vần/Nguyên âm + Âm cuối + Thanh điệu).
   - **Smart Auto-Switch EN ↔ VI + IT/Code Shield:**
     - Bảo vệ tuyệt đối các token kỹ thuật: `snake_case`, `camelCase`, `kebab-case`, `obj.prop`, URL, Windows/Unix paths, từ khóa CLI/lập trình (`git`, `docker`, `kubectl`, `ssh`, `sudo`, `const`, `var`, `fn`, `async`, `powershell`, ...).
     - Khi đang bật tiếng Việt mà gõ từ tiếng Anh hợp lệ → tự khôi phục từ tiếng Anh gốc và chuyển sang `ENG`; khi đang ở `ENG` mà gõ từ Telex hợp lệ tiếng Việt → tự chuyển sang `VIE` (tùy chọn bật/tắt).
     - Hoàn tác tức thì bằng `Backspace` / `Esc`; khoảng tạm dừng tự chuyển **5 giây** sau khi người dùng tự bấm phím chuyển tay.
   - **Custom Macros / Text Expansion:**
     - Mở rộng từ viết tắt do người dùng định nghĩa khi kết thúc từ.

2. **`viet-config`**
   - Lưu/đọc cấu hình tại `%LOCALAPPDATA%\VietRustIME\config.toml`.
   - Lưu bảng nhớ ngôn ngữ theo **App** (process executable name) và **Website** (host/domain).
   - **Diagnostic Logger (tắt mặc định):**
     - Không keylogging mặc định; tự động bỏ qua các ô nhập mật khẩu (`IsPassword`).
     - Khi bật thủ công: ghi state transition, độ trễ xử lý phím, lý do sửa/không sửa vào ring-buffer file tại `%LOCALAPPDATA%\VietRustIME\debug.log`.
   - Cơ chế thông báo reload cấu hình tức thì qua Windows Named Event (không polling tốn CPU).

3. **`viet-tsf` (`viet_tsf.dll` — x64 COM In-Process Server)**
   - Triển khai các interface chuẩn TSF: `ITfTextInputProcessorEx`, `ITfKeyEventSink`, `ITfCompositionSink`, `ITfEditSession`.
   - Hỗ trợ chuyển đổi chuẩn Windows (`Win + Space`) và phím chuyển nhanh nội bộ (`Ctrl + Shift` hoặc `Alt + Z`, tùy biến trong Settings).
   - **Crash-safety & Tương thích hệ thống:**
     - 100% điểm vào COM/FFI bọc `std::panic::catch_unwind` + cấu hình `panic = "unwind"` ở profile release.
     - Không đọc UIA/File I/O trên từng lần nhấn phím; chỉ cập nhật tên App/URL trình duyệt (Chrome/Edge/Firefox) ở sự kiện đổi focus/tab và cache lại.
     - Không phụ thuộc DLL runtime ngoài hệ điều hành Windows (`libgcc*`, `libwinpthread*`, `libstdc++*` bị cấm tuyệt đối).
     - Cấp quyền ACL `ALL APPLICATION PACKAGES (RX)` cho DLL khi cài đặt để chạy mượt trong AppContainer (Edge, Windows Terminal, UWP).
   - Kèm script triển khai/gỡ bỏ một lệnh: `scripts/install.ps1` và `scripts/uninstall.ps1`.

4. **`viet-tray` (`viet_tray.exe` — Pure Win32 Tray & Settings)**
   - Viết bằng Win32 API thuần (không Electron, không WebView2, không .NET runtime).
   - Mục tiêu tài nguyên: **< 5 MB RAM**, **~0% CPU khi idle**.
   - Hiển thị biểu tượng `V`/`E` ở khay hệ thống, dùng `assets/logo.ico` làm biểu tượng ứng dụng/cửa sổ Settings, hỗ trợ tự chạy cùng Windows (HKCU Run).

## 3. Phân công thực thi & Kiểm soát chất lượng
- **Implementer (`COMMAND_CODE` qua `D:/AI/Shared/harness/run_worker.py --role COMMAND_CODE`):**
  - Mặc định chạy model `deepseek/deepseek-v4.1-flash` (`--effort max`), tự rà soát và tự sửa tối thiểu 2–3 vòng trước khi bàn giao từng giai đoạn.
  - Chỉ nâng lên `minimax/minimax-m4` nếu gặp bài toán COM/TSF cực khó (không dùng `deepseek-v4-pro`).
- **Architect, Reviewer & Heavy Stress Tester (Main Agent):**
  - Kiểm tra toàn bộ diff (đặc biệt `unsafe`, COM reference counting, ranh giới FFI, bộ nhớ).
  - Viết và chạy bộ kiểm thử độc lập: corpus âm tiết tiếng Việt, từ khóa IT/tiếng Anh, chuỗi gõ nhanh hoán vị, fuzz/property tests chống panic, benchmark < 1ms/phím và kiểm thử thực tế trên Windows 11.
