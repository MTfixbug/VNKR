<div align="center">

<img src="assets/logo.png" width="128" alt="VNKR logo">

# VNKR

**Bộ gõ tiếng Việt Telex & VNI cho Windows 11. Chạy như bàn phím hệ thống, viết bằng Rust, cài bằng một file.**

[![Release](https://img.shields.io/badge/version-v1.9.1-C84B31)](https://github.com/MTfixbug/VNKR/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2011%20x64-0078D4)](https://github.com/MTfixbug/VNKR)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)
[![Rust](https://img.shields.io/badge/built%20with-Rust-orange)](https://github.com/MTfixbug/VNKR)

[Tải về](#tải-về) · [So sánh](#so-sánh-với-các-bộ-gõ-khác) · [Cài đặt](#cài-đặt-trong-1-phút) · [Xử lý sự cố](#xử-lý-sự-cố) · [Báo lỗi](https://github.com/MTfixbug/VNKR/issues)

</div>

---

## Vì sao chọn VNKR

- **Là bàn phím hệ thống.** VNKR đăng ký qua Text Services Framework (TSF) nên chạy bên trong tiến trình của ứng dụng đang gõ. Bộ gõ hoạt động trong trình duyệt Chromium và Firefox, Electron, UWP, Windows Terminal và cả ứng dụng chạy quyền Administrator, không cần chạy riêng bộ gõ bằng quyền cao.
- **Gõ Anh và Việt xen kẽ không phải bấm chuyển liên tục.** Đường dẫn, URL, cờ dòng lệnh (`--flag`), biến môi trường (`$PATH`), `snake_case` và `camelCase` được giữ nguyên. Gõ hai từ tiếng Anh liên tiếp thì VNKR tự chuyển sang chế độ English.
- **Tự sửa lỗi gõ nhanh.** `viecj` ra `việc`, `ddiemr` ra `điểm`. Gõ sai dấu, chốt từ bằng Space, lùi lại bấm phím dấu mới thì VNKR sửa tại chỗ: `sữa` + `r` ra `sửa`. Gõ xong nhấn `Enter` trực tiếp trong ứng dụng chat (như Zalo) gửi tin ngay mà không bị xuống dòng hay nhảy con trỏ.
- **Mặc định mở Tiếng Việt (`Vi`) + Từ điển FST song ngữ & TSF Lookback (mới ở `1.9.0`):** tự kích hoạt VNKR ở chế độ `Vi` (trừ ô mật khẩu, Remote Desktop, `[per_app]`, `[per_site]`, `[per_title]`), tra cứu từ điển nén 5,069 từ Anh/IT trong `< 0.01 ms` và đọc ngược 1–2 từ liền trước để không dính dấu ngay từ từ tiếng Anh đầu tiên (`fix for`, `check docs`, `gửi mail`, `con nas`, `ổ sas`, `file tar`, `bus ram`, `khai báo var`).
- **Bôi đen sửa chính tả (`Ctrl + Alt + V`, mới ở `1.9.0`):** ưu tiên ghi trực tiếp qua TSF, fallback clipboard 6 tầng an toàn (giữ nguyên `CF_HTML`, khóa code block, URL, đường dẫn, part number `R760xs`/`ME5024`/`XGS3100`, IP/CIDR, viết tắt `NAS`/`VLAN`/`RAID`, và tự mở Diff Popup nếu HTML quá phức tạp).
- **Khởi tạo & chuyển đổi `V ↔ E` ổn định (mới ở `1.9.1`):** tự đăng ký bền vững VNKR vào `WinUserLanguageList` (`vi`) và đặt làm bộ gõ mặc định (`Set-WinDefaultInputMethodOverride`) mà không đổi ngôn ngữ hiển thị Windows; click trái icon khay hệ thống đổi nhanh `V ↔ E`, menu chuột phải có **Chuyển sang Tiếng Việt / English** và **Kích hoạt bàn phím VNKR (vi-VN)**.
- **Nhỏ gọn.** Bộ cài `2.37 MB` (`<= 4 MB`), lõi `viet-engine` `#![forbid(unsafe_code)]`, giao diện 100% Win32 Native.
- **Dữ liệu nằm trên máy bạn.** VNKR bỏ qua ô mật khẩu, không đọc và không ghi log nội dung ở đó. Cấu hình và log chẩn đoán (tắt mặc định) chỉ lưu trong `%LOCALAPPDATA%\VNKR`.

---

## Tải về

| Tệp | Dùng cho |
|---|---|
| [`VNKR-Setup.exe`](https://github.com/MTfixbug/VNKR/releases/latest) | Bộ cài đơn tệp (`2.37 MB`), có giao diện đồ họa và chế độ dòng lệnh |
| [`SHA256SUMS.txt`](https://github.com/MTfixbug/VNKR/releases/latest) | Mã băm SHA-256 để đối chiếu file vừa tải |

Chỉ tải từ trang [Releases](https://github.com/MTfixbug/VNKR/releases) của repo này.

**Yêu cầu:** Windows 11 (64-bit). Cần quyền Administrator một lần để đăng ký bộ gõ vào hệ thống.

**Kiểm tra file tải về (`v1.9.1`):**

```powershell
Get-FileHash .\VNKR-Setup.exe -Algorithm SHA256
```

SHA256 chính thức của `VNKR-Setup.exe` (`v1.9.1`, `2,482,176 bytes`): `CEFA3527066AE003E5B15318CF1E6D7DA0A9ACD84CFEB1AC6F2A776053E57BCD`. Bạn cũng tự build được từ mã nguồn, xem [Build từ source](#build-từ-source).

> **Windows SmartScreen cảnh báo "unknown publisher"?** File phát hành hiện chưa gắn chữ ký số. Sau khi đối chiếu mã băm khớp, chọn *More info*, rồi *Run anyway*.

---

## Cài đặt trong 1 phút

1. Tải `VNKR-Setup.exe`, chạy file, chọn **Yes** ở hộp thoại UAC.
2. Bấm **Cài đặt**. Nếu máy đang chạy UniKey hoặc EVKey, giữ ô dừng bộ gõ xung đột được chọn.
3. Bấm `Win + Space`, chọn **VNKR (vi-VN)**.
4. Gõ thử `Vieetj`, kết quả đúng là `Việt`. Bấm `Ctrl + Shift` để đổi giữa V (Việt) và E (English).

**Triển khai hàng loạt (không giao diện, cần quyền Administrator):**

```powershell
.\VNKR-Setup.exe --install --silent
.\VNKR-Setup.exe --uninstall --silent
```

---

## So sánh với các bộ gõ khác

Bảng dưới đối chiếu theo thông tin kiến trúc và tài liệu công khai của từng phần mềm. Chỗ VNKR chưa có cũng ghi thẳng, để bạn chọn đúng công cụ ngay từ đầu.

| Tiêu chí | **VNKR** | Bộ gõ mặc định Windows 11 | UniKey | EVKey |
|---|---|---|---|---|
| Hệ điều hành | Windows 11 (64-bit, API tương thích Windows 10 1809+) | Có sẵn trong Windows | Windows, có bản Linux | Windows, macOS |
| Kiểu gõ | Telex, VNI | Telex, VNI | Telex, VNI, VIQR, Microsoft, tự định nghĩa | Telex, VNI, VIQR |
| Bảng mã | Unicode | Unicode | Unicode, TCVN3, VNI Windows, VIQR và nhiều bảng mã khác | Nhiều bảng mã |
| Cách hoạt động | IME hệ thống (TSF) | IME hệ thống | Ứng dụng chạy nền | Keyboard hook kết hợp IME |
| Ứng dụng chạy quyền Administrator | Gõ được, không cần chạy bộ gõ bằng quyền cao | Gõ được | Khi không gõ được, hướng dẫn phổ biến là chạy UniKey bằng quyền Administrator | Có tùy chọn chạy quyền Admin |
| Cần tải và cài thêm | Có (khoảng 1.8 MB) | Không | Có | Có |

**Vikey và VNKey** thuộc thế hệ bộ gõ đời đầu, nhắm tới Windows XP đến Windows 10 và ít được cập nhật cho các ứng dụng hiện đại trên Windows 11.

**Chạy hai bộ gõ cùng lúc gây xung đột** (mất dấu, chữ nhảy loạn). Dù chọn công cụ nào, hãy chỉ bật một bộ gõ tiếng Việt tại một thời điểm.

### Bài thử 60 giây: tự so sánh bằng chính bộ gõ của bạn

Gõ cùng các chuỗi phím dưới đây vào Notepad, VS Code hoặc Chrome bằng bộ gõ bạn đang dùng, rồi đối chiếu với kết quả của VNKR.

| Bạn gõ | VNKR cho ra | Kiểm tra điều gì |
|---|---|---|
| `truongwf` | `trường` | Telex tự do, dấu ở cuối từ |
| `tieengs` | `tiếng` | Telex tự do, mũ và dấu tách rời |
| `viecj` | `việc` | Sửa lỗi thiếu mũ `ê` khi gõ nhanh |
| `ddiemr` | `điểm` | Sửa lỗi thiếu mũ `ê` khi gõ nhanh |
| `TRUONGWF` | `TRƯỜNG` | Giữ đúng chữ hoa |
| `suwax`, Space, Backspace, `r` | `sửa` | Lùi lại sửa dấu từ đã chốt |
| `$PATH`, `--flag`, `snake_case`, `.env` | Giữ nguyên | Bảo vệ token kỹ thuật khi đang ở chế độ Việt |
| Gõ dở `xin` rồi `Ctrl + A`, `Backspace` | Xóa toàn bộ văn bản | Không bỏ sót vùng đang bôi đen |
| Gõ `gaf` (chưa bấm Space) rồi `Enter` trong app chat | `gà` + gửi tin ngay | Kết thúc composition sạch trước khi app nhận `Enter` |

### Chọn VNKR khi

- Bạn dùng Windows 11 (64-bit), gõ Telex hoặc VNI và bảng mã Unicode.
- Bạn gõ nhiều trong terminal, VS Code, trình duyệt, ứng dụng chat Electron hoặc phần mềm chạy quyền Administrator.
- Bạn trộn tiếng Anh và tiếng Việt liên tục (code, tài liệu kỹ thuật, email công việc).
- Bạn muốn bộ gõ nhỏ, mã nguồn công khai để tự kiểm tra và tự build.

### Chọn công cụ khác khi

- Bạn cần kiểu gõ VIQR hoặc cần bảng mã TCVN3, VNI Windows: dùng **UniKey** hoặc **EVKey**.
- Bạn dùng macOS: dùng **EVKey**. Bạn dùng Linux: dùng **UniKey**.
- Bạn chỉ cần Telex hoặc VNI cơ bản và không muốn cài thêm gì: dùng **bộ gõ mặc định của Windows 11** (Settings, Time & language, Language & region).
- Tổ chức của bạn bắt buộc phần mềm có chữ ký số: VNKR hiện chưa có.

---

## Tính năng

### Lõi gõ Telex & VNI

- **Telex chuẩn và gõ tự do:** bỏ dấu ở vị trí bất kỳ trong từ. `aa` ra `â`, `aw` ra `ă`, `ee` ra `ê`, `oo` ra `ô`, `ow` ra `ơ`, `uw` ra `ư`, `dd` ra `đ`.
- **Kiểu gõ VNI (mới từ `1.8.0`):** chọn **VNI** trong Cài đặt (`1`–`5` cho dấu thanh sắc/huyền/hỏi/ngã/nặng, `0` xóa dấu, `6` mũ `â/ê/ô`, `7` móc `ơ/ư`, `8` trăng `ă`, `9` nét `đ`); gõ lặp hai phím số (`a11` → `a1`) để hoàn nguyên ký tự số và tự bảo vệ chuỗi số/IT (`123456`, `v1.0.31`, URL).
- **Dấu thanh:** `s` sắc, `f` huyền, `r` hỏi, `x` ngã, `j` nặng, `z` xóa dấu.
- **Hai kiểu đặt dấu:** truyền thống (`hòa`, `thúy`) hoặc mới (`hoà`, `thuý`), đổi trong Cài đặt.
- **Hoàn nguyên bằng cách gõ lặp:** `aaa` ra `aa`, `ddd` ra `dd`.
- **Kiểm tra chính tả:** từ không hợp lệ trong tiếng Việt tự trả về phím gốc khi kết thúc từ.
- **Phím `Esc`:** trả từ đang gõ dở về đúng chuỗi phím thô.
- **Hàng phím số và dấu câu luôn đúng QWERTY:** `1234567890` không bị biến dạng khi đang ở chế độ Việt.

### Sửa lỗi gõ nhanh

- Đảo phụ âm cuối (`trườgn` → `trường`, `miếgn` → `miếng`), thiếu mũ `ê` (`viecj` → `việc`), gõ nhầm lặp 3 nguyên âm (`raaast` → `rất`, `khooong` → `không`), đảo cặp nguyên âm (`haocwj` → `hoặc`, `cias` → `cái`), quên dấu thanh ở vần khép (`khawc` → `khắc`, `dduowc` → `được`).
- Sửa dấu từ đã chốt: `sữa`, Space, Backspace, `r` ra `sửa` (hoặc `3` trong chế độ VNI).
- **Đoán từ và sửa lỗi theo ngữ cảnh (tùy chọn tắt mặc định):** Khi bật **Đoán từ và sửa lỗi theo ngữ cảnh (Việt / Anh)** trong Cài đặt → Nâng cao, VNKR ưu tiên khoảng cách phím QWERTY, phân tích cụm 2 từ tiếng Việt và từ điển tiếng Anh để sửa chữ thiếu/lệch ký tự (`điểm yêu` → `điểm yếu`, `gõi` → `gõ`, `viếc` → `viết`, `phỉa` → `phải`, `chìa hóa` → `chìa khóa`, `unikley` → `unikey`, `evryone` → `everyone`) mà vẫn giữ nguyên các cụm hợp lệ (`văn hóa`, `hóa học`).
- Chỉ áp dụng khi kết quả sau sửa là âm tiết hoặc từ hợp lệ, không động vào từ đúng.

### Tiếng Anh và code

- **IT/Code Shield** giữ nguyên đường dẫn file, URL, cờ CLI, biến môi trường, `snake_case`, `camelCase`, dotfile (`.env`) và chuỗi số, hex.
- **Tự chuyển Anh và Việt:** gõ hai từ tiếng Anh liên tiếp thì chuyển sang chế độ English. Tự tạm dừng 5 giây (chỉnh được) sau khi bạn đổi chế độ bằng tay hoặc bấm Backspace hoàn tác.

### Theo ngữ cảnh

- **Nhớ ngôn ngữ theo ứng dụng** (`code.exe` luôn English) và **theo website** (`github.com` luôn English trong Chrome, Edge, Firefox, Brave, Vivaldi, Opera). Quy tắc theo website được ưu tiên hơn quy tắc theo ứng dụng.
- **Gõ tắt (macro)** nhiều dòng, giữ đúng dấu `\` của đường dẫn Windows.
- **Teencode** (`ziệc`, `zậy`, `dzô`, `đc`, `ko`): đi qua kiểm tra ngữ âm mà không làm hỏng từ tiếng Anh.
- **Ô mật khẩu:** VNKR tự tắt xử lý phím, không đọc và không ghi log nội dung.

### Giao diện & tương tác TSF

- Biểu tượng `V` / `E` trên khay hệ thống và Language Bar, đồng bộ ngay khi đổi chế độ.
- Cửa sổ Cài đặt có chế độ thu gọn (4 tùy chọn chính) và chế độ nâng cao, hỗ trợ DPI từng màn hình.
- Chữ đang gõ không bị gạch chân theo mặc định. Bật lại trong Cài đặt, Nâng cao, **Hiện gạch dưới khi đang gõ**.
- Khi bôi đen văn bản (`Ctrl + A` hoặc kéo chuột) rồi bấm `Backspace` giữa chừng một từ đang gõ, ứng dụng xóa toàn bộ vùng chọn thay vì chỉ một ký tự và không tự nối nhầm vào từ cũ khi gõ tiếp.
- Khi đang ghép dở một từ và nhấn `Enter` trực tiếp trong ứng dụng chat (như Zalo), VNKR chốt sạch composition trước khi gửi phím `Enter` để không bị xuống dòng hoặc nhảy con trỏ về đầu.
- Tự kiểm tra bản cập nhật mới từ GitHub Releases (có thể bật/tắt trong Cài đặt, Nâng cao): khi có bản mới, tray hiển thị thông báo Windows 11 và hỏi **Yes** (Cài ngay) / **No** (Nhắc lại sau) / **Cancel** (Bỏ qua phiên bản này, lưu vào `skipped_version`).

### Phím tắt chuyển Anh và Việt

| Phím tắt | Ghi chú |
|---|---|
| `Ctrl + Shift` (mặc định) | Chỉ kích hoạt khi bấm và nhả sạch hai phím, không nhầm với `Ctrl+Shift+C`, `Ctrl+Shift+V`, `Ctrl+Shift+Esc` |
| `Alt + Z` | Chọn trong Cài đặt (đăng ký TSF Preserved Key; lưu ý tắt phím tắt Overlay `Alt + Z` trong NVIDIA App nếu bị phần mềm GPU chặn trước) |
| ``Alt + ` `` | Chọn trong Cài đặt |
| `Win + Space` | Phím hệ thống Windows, dùng để chọn bàn phím VNKR |

---

## Cấu hình

Mọi tùy chọn đổi được trong cửa sổ Cài đặt (nháy đúp biểu tượng khay hệ thống). Tệp cấu hình nằm ở `%LOCALAPPDATA%\VNKR\config.toml`, thay đổi có hiệu lực ngay, không cần khởi động lại.

```toml
default_mode = "Vi"              # "Vi" (mặc định) hoặc "En"
toggle_hotkey = "CtrlShift"      # "CtrlShift", "AltZ" hoặc "AltGrave"
proofread_hotkey = "CtrlAltV"    # "CtrlAltV", "CtrlAltS", "AltShiftV" hoặc "Disabled"
modern_orthography = false       # true: hoà, thuý. false: hòa, thúy
auto_switch = true               # tự chuyển sang English khi gõ 2 từ Anh liên tiếp

[per_app]
"code.exe" = "En"

[per_title]
"SSH Console" = "En"

[per_site]
"github.com" = "En"
```

Danh sách đầy đủ các khóa nằm trong [docs/TECHNICAL.md](docs/TECHNICAL.md#5-cấu-hình-và-registry).

---

## Quyền riêng tư và bảo mật

- Không xử lý phím trong ô mật khẩu và ngữ cảnh bị vô hiệu hóa của Windows.
- Log chẩn đoán tắt mặc định. Khi bật, log ghi cục bộ tại `%LOCALAPPDATA%\VNKR\diagnostic.log`, tự xoay vòng khi vượt 1 MB.
- Lõi xử lý ngôn ngữ (`viet-engine`) dùng `#![forbid(unsafe_code)]`, tách hoàn toàn khỏi lớp Win32 và COM.
- Cơ chế cập nhật chỉ chấp nhận HTTPS (TLS 1.2/1.3) từ repo `MTfixbug/VNKR`, bắt buộc đối chiếu SHA-256 với `SHA256SUMS.txt` và lưu tệp cài tạm trong `%LOCALAPPDATA%\VNKR\updates` thay vì thư mục tạm dùng chung; các tệp EXE khóa `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)` chống DLL hijacking.
- Bộ cài yêu cầu quyền Administrator vì phải ghi vào `HKLM` và `C:\Program Files\VNKR`. Bộ gõ sau đó chạy ở quyền người dùng thường.

---

## Xử lý sự cố

| Triệu chứng | Nguyên nhân thường gặp | Cách xử lý |
|---|---|---|
| Gõ không ra dấu | Đang ở chế độ `E`, hoặc chưa chọn bàn phím VNKR | Nhìn biểu tượng khay: `V` là chế độ Việt. Bấm `Win + Space` chọn VNKR |
| Chữ nhảy loạn, mất ký tự | Hai bộ gõ chạy cùng lúc | Thoát UniKey, EVKey và tắt khởi động cùng Windows của chúng |
| Từ tiếng Anh bị thêm dấu | Từ không nằm trong danh sách bảo vệ | Bấm `Esc` trước khi gõ Space để lấy lại phím gốc. Với ứng dụng hoặc website gõ nhiều tiếng Anh, đặt `En` trong `[per_app]` hoặc `[per_site]` |
| `w` đầu từ ra `ư` | Tùy chọn `w_to_u_horn` bật mặc định | Tắt trong Cài đặt, Nâng cao, **Gõ w đứng đầu ra ư** |
| App mở từ trước chưa nhận bản mới | App đang giữ DLL phiên bản cũ trong bộ nhớ | Thoát hẳn app (hoặc khởi động lại máy) để nạp `vnkr_tsf_1_9_1.dll` |
| `Alt + Z` không đổi sang English | `NVIDIA App` hoặc phần mềm overlay khác đang chiếm tổ hợp `Alt + Z` toàn hệ thống | Đổi phím tắt overlay trong NVIDIA App, hoặc chọn `Ctrl + Shift` / ``Alt + ` `` trong Cài đặt |
| Cần gửi log khi báo lỗi | | Bật Nâng cao, **Ghi log chẩn đoán**, tái hiện lỗi, rồi đính kèm `diagnostic.log` vào issue |

Chưa có trong bảng? [Tìm trong Issues](https://github.com/MTfixbug/VNKR/issues?q=is%3Aissue) trước, rồi mở issue mới kèm tên ứng dụng đang gõ và các phím bạn bấm.

---

## Gỡ cài đặt

Vào **Settings, Apps, Installed apps**, chọn **VNKR**, bấm Uninstall. Hoặc chạy:

```powershell
.\VNKR-Setup.exe --uninstall --silent
```

Bộ cài tự dọn bản `VietRustIME` cũ (tên trước đây của dự án) và chuyển `config.toml` sang thư mục `VNKR`.

---

## Giới hạn hiện tại

- Bảng mã chỉ hỗ trợ **Unicode** (kiểu gõ đã hỗ trợ **Telex** và **VNI**; VIQR, TCVN3, VNI Windows chưa hỗ trợ).
- Được QA chính thức trên Windows 11 (64-bit); Win32/TSF API tương thích Windows 10 1809+ (64-bit) nhưng chưa QA đầy đủ trên Windows 10.
- Cần quyền Administrator một lần để đăng ký COM/TSF hệ thống.
- File phát hành chưa gắn chữ ký số (Code Signing); dự án đã có giấy phép [MIT](LICENSE) và workflow CI sẵn sàng cho SignPath Foundation. Hãy đối chiếu mã băm SHA-256 trước khi chạy.

---

## Build từ source

Yêu cầu Rust (`x86_64-pc-windows-gnu`) và w64devkit.

```powershell
. .\scripts\env.ps1                          # nạp Rust và MinGW
cargo test --workspace --release             # chạy toàn bộ test (127/127)
cargo clippy --workspace --all-targets -- -D warnings
.\scripts\build-installer.ps1                # tạo dist\VNKR-Setup.exe
```

Kiến trúc, luồng xử lý, bảng GUID, registry và thông số đóng gói nằm ở [docs/TECHNICAL.md](docs/TECHNICAL.md).

---

## Đóng góp

Báo lỗi và đề xuất tính năng qua [GitHub Issues](https://github.com/MTfixbug/VNKR/issues). Pull request được hoan nghênh, hãy mở issue trước nếu thay đổi lớn để thống nhất hướng làm.

## Tác giả

Phùng Tấn Phúc.
