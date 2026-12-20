//! Opt-in context-aware bigram prediction and Damerau-Levenshtein typo repair (Vietnamese + English/Tech).

use crate::fst_dict::is_fst_english_word;
use crate::phonology::{compose_vowel, decompose_vowel, Tone};
use crate::shield::{is_en_mode_protected_word, is_it_keyword, is_known_english_word};

const VI_BIGRAMS: &[(&str, &str)] = &[
    // Khóa / Bảo mật / Hệ thống
    ("chìa", "khóa"),
    ("ổ", "khóa"),
    ("mở", "khóa"),
    ("đóng", "khóa"),
    ("mã", "khóa"),
    ("từ", "khóa"),
    ("bẻ", "khóa"),
    ("bảo", "mật"),
    ("mật", "khẩu"),
    ("tài", "khoản"),
    ("đăng", "nhập"),
    ("đăng", "xuất"),
    ("xác", "nhận"),
    ("xác", "minh"),
    ("xác", "thực"),
    ("tấn", "công"),
    ("lỗ", "hổng"),
    ("phân", "quyền"),
    ("quyền", "truy"),
    ("truy", "cập"),
    ("sao", "lưu"),
    ("khôi", "phục"),
    ("khởi", "động"),
    // Giao tiếp / Thiết bị / Phần mềm
    ("điện", "thoại"),
    ("máy", "tính"),
    ("máy", "chủ"),
    ("bàn", "phím"),
    ("màn", "hình"),
    ("phần", "mềm"),
    ("phần", "cứng"),
    ("hệ", "thống"),
    ("ứng", "dụng"),
    ("chương", "trình"),
    ("trình", "duyệt"),
    ("giao", "diện"),
    ("cấu", "hình"),
    ("tính", "năng"),
    ("chức", "năng"),
    ("bộ", "gõ"),
    ("cài", "đặt"),
    ("gỡ", "bỏ"),
    ("cập", "nhật"),
    ("phiên", "bản"),
    ("thông", "báo"),
    ("thông", "tin"),
    ("kết", "nối"),
    ("kiểm", "tra"),
    ("chính", "tả"),
    ("tiếng", "việt"),
    ("tiếng", "anh"),
    ("ngôn", "ngữ"),
    ("tùy", "chọn"),
    ("mặc", "định"),
    ("mã", "nguồn"),
    ("dữ", "liệu"),
    ("văn", "bản"),
    ("ký", "tự"),
    ("con", "trỏ"),
    ("vùng", "chọn"),
    ("phím", "tắt"),
    ("bảng", "mã"),
    ("khay", "hệ"),
    ("chỉnh", "sửa"),
    ("sửa", "lỗi"),
    ("khắc", "phục"),
    ("hoàn", "thiện"),
    ("nâng", "cấp"),
    ("phát", "triển"),
    ("triển", "khai"),
    ("vận", "hành"),
    ("tốc", "độ"),
    ("hiệu", "năng"),
    ("bộ", "nhớ"),
    ("ổ", "cứng"),
    ("mạng", "lưới"),
    ("đường", "dẫn"),
    ("thư", "mục"),
    ("tệp", "tin"),
    // Cụm từ thông dụng hàng ngày (cần giữ nguyên các cặp hợp lệ như văn hóa, hóa học, tự động hóa...)
    ("văn", "hóa"),
    ("hóa", "học"),
    ("hóa", "đơn"),
    ("tự", "động"),
    ("động", "hóa"),
    ("hiện", "đại"),
    ("số", "hóa"),
    ("chuẩn", "hóa"),
    ("công", "việc"),
    ("trường", "hợp"),
    ("trường", "học"),
    ("đại", "học"),
    ("sinh", "viên"),
    ("học", "sinh"),
    ("giáo", "viên"),
    ("nhân", "viên"),
    ("khách", "hàng"),
    ("người", "dùng"),
    ("người", "việt"),
    ("việt", "nam"),
    ("thành", "phố"),
    ("hồ", "chí"),
    ("chí", "minh"),
    ("hà", "nội"),
    ("vấn", "đề"),
    ("thời", "gian"),
    ("hôm", "nay"),
    ("ngày", "mai"),
    ("tuần", "sau"),
    ("tháng", "này"),
    ("năm", "nay"),
    ("buổi", "sáng"),
    ("buổi", "chiều"),
    ("buổi", "tối"),
    ("cảm", "ơn"),
    ("xin", "lỗi"),
    ("xin", "chào"),
    ("tạm", "biệt"),
    ("vui", "lòng"),
    ("chính", "xác"),
    ("nhanh", "chóng"),
    ("ổn", "định"),
    ("an", "toàn"),
    ("hoàn", "toàn"),
    ("thường", "xuyên"),
    ("liên", "tục"),
    ("trực", "tiếp"),
    ("tương", "tác"),
    ("phản", "hồi"),
    ("đề", "xuất"),
    ("yêu", "cầu"),
    ("hỗ", "trợ"),
    ("hướng", "dẫn"),
    ("giải", "pháp"),
    ("kết", "quả"),
    ("nguyên", "nhân"),
    ("ảnh", "hưởng"),
    ("xung", "đột"),
    ("tương", "thích"),
    ("biểu", "tượng"),
    ("cửa", "sổ"),
    ("thanh", "công"),
    ("thất", "bại"),
    ("tiến", "trình"),
    ("dịch", "vụ"),
    ("máy", "ảo"),
    ("lưu", "trữ"),
    ("sao", "chép"),
    ("dán", "văn"),
    ("đồng", "bộ"),
    ("tải", "về"),
    ("gửi", "tin"),
    ("tin", "nhắn"),
    ("cuộc", "họp"),
    ("báo", "cáo"),
    ("tài", "liệu"),
    ("hợp", "đồng"),
    ("thanh", "toán"),
    ("giao", "dịch"),
    ("ngân", "hàng"),
    ("chứng", "từ"),
    ("công", "ty"),
    ("doanh", "nghiệp"),
    ("dự", "án"),
    ("kế", "hoạch"),
    ("mục", "tiêu"),
    ("chất", "lượng"),
    ("tiêu", "chuẩn"),
    ("quy", "trình"),
    ("nghiệp", "vụ"),
    ("kiểm", "soát"),
    ("giám", "sát"),
    ("cảnh", "báo"),
    ("sự", "cố"),
    ("rủi", "ro"),
    ("biện", "pháp"),
    ("phương", "án"),
    ("tình", "huống"),
    ("nội", "dung"),
    ("chi", "tiết"),
    ("tổng", "quan"),
    ("tóm", "tắt"),
    // Mở rộng hội thoại & thao tác gõ/soạn thảo
    ("bài", "viết"),
    ("cách", "viết"),
    ("viết", "nhanh"),
    ("viết", "chữ"),
    ("gõ", "nhanh"),
    ("đoán", "từ"),
    ("ngữ", "cảnh"),
    ("bỏ", "qua"),
    ("khó", "chịu"),
    ("hoạt", "động"),
    ("tuyệt", "vời"),
    ("quan", "trọng"),
    ("cần", "thiết"),
    ("hợp", "lệ"),
    ("tất", "cả"),
    ("mới", "nhất"),
    ("sử", "dụng"),
    ("bắt", "đầu"),
    ("kết", "thúc"),
    ("tiếp", "tục"),
    ("thay", "đổi"),
    ("chuyển", "đổi"),
    ("kỹ", "thuật"),
    ("công", "nghệ"),
    ("cấu", "trúc"),
    ("hạ", "tầng"),
    ("bảo", "trì"),
    ("nâng", "cao"),
    ("tùy", "biến"),
    ("mở", "rộng"),
    ("đặc", "biệt"),
    ("nghiêm", "trọng"),
    ("phù", "hợp"),
    ("đơn", "giản"),
    ("phức", "tạp"),
    ("nhẹ", "nhàng"),
    ("mượt", "mà"),
    ("rõ", "ràng"),
    ("bình", "thường"),
    ("sẵn", "sàng"),
    ("bôi", "đen"),
    ("xuống", "dòng"),
    ("chính", "sách"),
    ("nguyên", "tắc"),
    ("kinh", "nghiệm"),
    ("hiệu", "quả"),
    ("rất", "nhiều"),
    ("nhất", "định"),
    ("giải", "thích"),
    ("xác", "định"),
    ("thiết", "lập"),
    ("cài", "lại"),
    ("khởi", "tạo"),
    ("biên", "dịch"),
    ("đóng", "gói"),
    ("phát", "hành"),
    // Cụm sửa lỗi nhanh & hội thoại phổ biến
    ("điểm", "yếu"),
    ("điểm", "mạnh"),
    ("điểm", "cộng"),
    ("điểm", "trừ"),
    ("thói", "quen"),
    ("chữ", "ký"),
    ("ký", "số"),
    ("kiểu", "gõ"),
    ("từ", "điển"),
    ("xử", "lý"),
    ("tối", "ưu"),
    ("chắc", "chắn"),
    ("hoàn", "thành"),
    ("nhắc", "lại"),
    ("kiểm", "chứng"),
    ("tự", "sửa"),
    ("sửa", "lại"),
    ("lỗi", "chính"),
    ("chưa", "được"),
    ("không", "được"),
    ("có", "thể"),
    ("như", "thế"),
    ("như", "vậy"),
    ("như", "nào"),
    ("tại", "sao"),
    ("vì", "sao"),
    ("bao", "nhiêu"),
    ("bao", "giờ"),
    ("khi", "nào"),
    ("bây", "giờ"),
    ("lúc", "nào"),
    ("một", "số"),
    ("một", "chút"),
    ("một", "ít"),
    ("tất", "nhiên"),
    ("đương", "nhiên"),
    ("hiển", "nhiên"),
    ("dĩ", "nhiên"),
    ("tuy", "nhiên"),
    ("thực", "tế"),
    ("thực", "sự"),
    ("thực", "hiện"),
    ("thực", "thi"),
    ("áp", "dụng"),
    ("phân", "tích"),
    ("đánh", "giá"),
    ("so", "sánh"),
    ("thống", "kê"),
    ("khảo", "sát"),
    ("nghiên", "cứu"),
    ("thử", "nghiệm"),
    ("trải", "nghiệm"),
    ("cải", "thiện"),
    ("cải", "tiến"),
    ("điều", "chỉnh"),
    ("điều", "kiện"),
    ("điều", "khiển"),
    ("phản", "ánh"),
    ("trao", "đổi"),
    ("thảo", "luận"),
    ("thống", "nhất"),
    ("quyết", "định"),
    ("hướng", "tới"),
    ("liên", "quan"),
    ("liên", "hệ"),
    ("tham", "khảo"),
    ("tham", "gia"),
    ("phụ", "thuộc"),
    ("tương", "ứng"),
    ("độc", "lập"),
    ("trực", "quan"),
    ("linh", "hoạt"),
    ("chuyên", "nghiệp"),
    ("hiệu", "suất"),
    ("tài", "nguyên"),
    ("băng", "thông"),
    ("độ", "trễ"),
    ("lưu", "lượng"),
    ("máy", "trạm"),
    ("hệ", "điều"),
    ("điều", "hành"),
    ("bộ", "cài"),
    ("gỡ", "cài"),
    ("bản", "cập"),
    ("dòng", "lệnh"),
    ("quản", "trị"),
    ("quản", "lý"),
    ("bảo", "vệ"),
    ("mã", "hóa"),
    ("giải", "mã"),
    ("chứng", "chỉ"),
    ("chữ", "viết"),
    ("gõ", "chữ"),
    ("sai", "chính"),
    ("rất", "thiếu"),
    ("rất", "tốt"),
    ("rất", "hay"),
    ("rất", "tệ"),
    ("rất", "kỹ"),
    ("rất", "nhanh"),
    ("rất", "chậm"),
    ("rất", "khó"),
    ("rất", "dễ"),
];

/// High-confidence Vietnamese fast-typing non-words (including structurally valid phonology non-words
/// like `viếc` -> `viết`, `gõi` -> `gõ`, or missing-coda slips) repaired when opt-in `smart_predict` is enabled.
const VI_NONWORD_TYPOS: &[(&str, &str)] = &[
    ("viếc", "viết"),
    ("viêt", "viết"),
    ("gõi", "gõ"),
    ("phỉa", "phải"),
    ("raát", "rất"),
    ("hoạc", "hoặc"),
    ("đươc", "được"),
    ("khôg", "không"),
    ("nhưg", "nhưng"),
    ("cũg", "cũng"),
    ("đag", "đang"),
    ("trôg", "trông"),
    ("dùg", "dùng"),
    ("cùg", "cùng"),
    ("đúg", "đúng"),
    ("xog", "xong"),
    ("bằg", "bằng"),
    ("rằg", "rằng"),
    ("tìh", "tình"),
    ("mìh", "mình"),
    ("bìh", "bình"),
    ("hìh", "hình"),
    ("bảg", "bảng"),
    ("ngườ", "người"),
    ("phả", "phải"),
    ("khoả", "khoảng"),
    ("chuẩ", "chuẩn"),
    ("chuyể", "chuyển"),
    ("quyề", "quyền"),
    ("nguyễ", "nguyễn"),
    ("nghiệ", "nghiệp"),
    ("triệ", "triệu"),
    ("nhiề", "nhiều"),
    ("chiề", "chiều"),
    ("riê", "riêng"),
    ("phiê", "phiên"),
    ("khiế", "khiến"),
    ("tưởn", "tưởng"),
    ("trườn", "trường"),
    ("chươn", "chương"),
    ("phươn", "phương"),
    ("thườn", "thường"),
    ("hướn", "hướng"),
    ("trườg", "trường"),
    ("tiếg", "tiếng"),
    ("nhữg", "những"),
    ("chíh", "chính"),
    ("thàh", "thành"),
    ("chươg", "chương"),
    ("phươg", "phương"),
    ("thườg", "thường"),
    ("khoảg", "khoảng"),
    ("tườg", "tường"),
    ("tưởg", "tưởng"),
    ("hiệ", "hiện"),
    ("điệ", "điện"),
    ("biế", "biết"),
    ("nhấ", "nhất"),
    ("thiế", "thiết"),
    ("tiệ", "tiện"),
    ("chuyệ", "chuyện"),
    ("rấ", "rất"),
    ("rồy", "rồi"),
    ("tôy", "tôi"),
    ("ngườy", "người"),
    ("mườy", "mười"),
    ("bôk", "bộ"),
    ("tronh", "trong"),
    ("lênj", "lệnh"),
    ("lện", "lệnh"),
    ("cungz", "cũng"),
    ("ngươid", "người"),
];

/// High-confidence 2-word Vietnamese contextual replacements:
/// `(wrong_prev, wrong_cur, fixed_prev, fixed_cur)`.
/// Both forward (Word-2) and retroactive (Word-1) corrections are supported.
pub const VI_TWO_WORD_CONTEXT_FIXES: &[(&str, &str, &str, &str)] = &[
    ("so", "sáng", "so", "sánh"),
    ("đặt", "biết", "đặc", "biệt"),
    ("đặt", "biệt", "đặc", "biệt"),
    ("bửa", "nay", "bữa", "nay"),
    ("chia", "sẽ", "chia", "sẻ"),
    ("phát", "triễn", "phát", "triển"),
    ("sữa", "lỗi", "sửa", "lỗi"),
    ("sữa", "chữa", "sửa", "chữa"),
    ("chỉnh", "sữa", "chỉnh", "sửa"),
    ("điểm", "yêu", "điểm", "yếu"),
    ("chìa", "hóa", "chìa", "khóa"),
    ("cập", "nhập", "cập", "nhật"),
    ("suy", "nghỉ", "suy", "nghĩ"),
    ("giử", "gìn", "giữ", "gìn"),
];

/// Short Vietnamese chat/teencode abbreviations that must never be altered by typo/missing-letter predictors.
const PROTECTED_CHAT_ABBREVS: &[&str] = &[
    "bh", "dc", "kh", "ko", "mk", "ok", "oke", "sp", "tks", "vd", "đc",
];

#[inline]
pub fn is_protected_chat_abbrev(word_lower: &str) -> bool {
    PROTECTED_CHAT_ABBREVS.binary_search(&word_lower).is_ok()
}

const VI_FREQ_SYLLABLES: &[&str] = &[
    "không",
    "người",
    "trường",
    "được",
    "thoại",
    "khoảng",
    "chương",
    "phương",
    "thường",
    "hướng",
    "tưởng",
    "nghiệp",
    "nghiêm",
    "nghiên",
    "nghiệm",
    "chuyên",
    "chuyển",
    "chuyện",
    "nguyễn",
    "nguyên",
    "khuyến",
    "khiến",
    "thuận",
    "quyền",
    "nguyện",
    "quyết",
    "thuyết",
    "tuyệt",
    "duyệt",
    "chuẩn",
    "khẳng",
    "khoảnh",
    "giảng",
    "hoàng",
    "quảng",
    "thắng",
    "trắng",
    "phẳng",
    "nhiều",
    "thiếu",
    "chiều",
    "triệu",
    "nghiêng",
    "tiếng",
    "miếng",
    "biếng",
    "riêng",
    "phiên",
    "khiển",
    "chiến",
    "chiếc",
    "thành",
    "chính",
    "những",
    "trong",
    "ngoài",
    "trước",
    "thuộc",
    "khách",
    "khoản",
    "khẩu",
    "thoải",
    "chỉa",
    "khóa",
    "viết",
    "việc",
    "tiếng",
    "kiểm",
    "điểm",
    "nhanh",
    "chậm",
    "đúng",
    "sai",
    "thêm",
    "nhưng",
    "nhiều",
    "cũng",
    "đang",
    "được",
    "phải",
    "giúp",
    "nhắn",
    "trình",
    "dùng",
    "cùng",
    "bằng",
    "rằng",
    "tình",
    "mình",
    "bình",
    "hình",
    "bảng",
    "phòng",
    "chống",
    "trống",
    "giống",
    "công",
    "hồng",
    "đồng",
    "tổng",
    "cổng",
    "thông",
    "khổng",
    "phần",
    "phận",
    "nhận",
    "cần",
    "gần",
    "lần",
    "tần",
    "tuần",
    "xuất",
    "luật",
    "thuật",
    "chất",
    "nhất",
    "thật",
    "mật",
    "bật",
    "cập",
    "nhập",
    "lập",
    "tập",
    "hợp",
    "tiếp",
    "trực",
    "thực",
    "mức",
    "chức",
    "sức",
    "thức",
    "lược",
    "nước",
    "bước",
    "ngược",
    "phước",
    "khắc",
    "chắc",
    "đặc",
    "hoặc",
    "bắt",
    "tắt",
    "mắt",
    "cắt",
    "sắp",
    "gặp",
    "khắp",
    "lặp",
    "điện",
    "hiện",
    "tiện",
    "diện",
    "biến",
    "tiến",
    "kiến",
    "miễn",
    "nhiên",
    "liên",
    "đầu",
    "cuối",
    "giữa",
    "trên",
    "dưới",
    "cạnh",
    "quanh",
    "sáng",
    "chiều",
    "tối",
    "ngày",
    "tháng",
    "hôm",
    "nay",
    "mai",
    "xong",
    "thôi",
    "rồi",
    "luôn",
    "ngay",
    "vậy",
    "thế",
    "nào",
    "nếu",
    "như",
    "theo",
    "từ",
    "câu",
    "chữ",
    "lỗi",
    "sửa",
    "gõ",
];

const EN_TECH_DICT: &[&str] = &[
    "unikey",
    "evkey",
    "vikey",
    "vietkey",
    "viettype",
    "windows",
    "microsoft",
    "github",
    "gitlab",
    "google",
    "chrome",
    "firefox",
    "safari",
    "vivaldi",
    "opera",
    "electron",
    "vscode",
    "terminal",
    "powershell",
    "command",
    "console",
    "docker",
    "kubernetes",
    "proxmox",
    "vmware",
    "cisco",
    "fortinet",
    "python",
    "golang",
    "typescript",
    "javascript",
    "postgres",
    "postgresql",
    "database",
    "server",
    "client",
    "network",
    "security",
    "password",
    "backdoor",
    "keyboard",
    "install",
    "uninstall",
    "installer",
    "update",
    "upgrade",
    "download",
    "upload",
    "release",
    "version",
    "feature",
    "feedback",
    "notification",
    "message",
    "settings",
    "config",
    "default",
    "system",
    "service",
    "process",
    "memory",
    "storage",
    "backup",
    "restore",
    "switch",
    "language",
    "english",
    "vietnamese",
    "document",
    "project",
    "commit",
    "branch",
    "merge",
    "review",
    "benchmark",
    "performance",
    "latency",
    "monitor",
    "script",
    "function",
    "return",
    "import",
    "export",
    "struct",
    "string",
    "number",
    "boolean",
    "option",
    "result",
    "error",
    "warning",
    "success",
    "failed",
    "verify",
    "testing",
    "debug",
    "logging",
    "profile",
    "account",
    "domain",
    "browser",
    "website",
    "internet",
    "protocol",
    "firewall",
    "gateway",
    "routing",
    "cluster",
    "container",
    "virtual",
    "machine",
    "hardware",
    "software",
    "firmware",
    "driver",
    "kernel",
    "platform",
    "desktop",
    "laptop",
    "screen",
    "display",
    "window",
    "button",
    "dialog",
    "checkbox",
    "layout",
    "design",
    "interface",
    "support",
    "problem",
    "solution",
    "question",
    "answer",
    "please",
    "thanks",
    "because",
    "between",
    "through",
    "without",
    "another",
    "already",
    "always",
    "should",
    "would",
    "could",
    "before",
    "after",
    "change",
    "create",
    "delete",
    "remove",
    "search",
    "select",
    "format",
    "simple",
    "stable",
    "normal",
    "custom",
    "manual",
    "global",
    "local",
    "public",
    "private",
    "secret",
    "access",
    "control",
    "permission",
    "request",
    "response",
    "status",
    "active",
    "enable",
    "disable",
    "start",
    "restart",
    "shutdown",
    "session",
    "context",
    "selection",
    "clipboard",
    "shortcut",
    "hotkey",
    "predict",
    "engine",
    "compiler",
    "library",
    "package",
    "module",
    "manifest",
    "registry",
    "checksum",
    "sha256",
    "certificate",
    "signature",
    "everyone",
    "everything",
    "everybody",
    "everywhere",
    "someone",
    "something",
    "anyone",
    "anything",
    "nothing",
    "nobody",
    "welcome",
    "morning",
    "evening",
    "friend",
    "friends",
    "happy",
    "awesome",
    "amazing",
    "perfect",
    "actually",
    "probably",
    "definitely",
    "understand",
    "remember",
    "believe",
    "different",
    "important",
    "possible",
    "available",
    "developer",
    "computer",
    "receive",
    "separate",
    "several",
    "together",
    "tomorrow",
    "yesterday",
    "schedule",
    "calendar",
    "customer",
    "product",
    "quality",
    "experience",
    "community",
    "comment",
    "continue",
    "complete",
    "confirm",
    "cancel",
    "general",
    "personal",
    "original",
    "national",
    "forever",
    "however",
    "therefore",
    "decide",
    "deliver",
    "discover",
    "device",
    "element",
    "component",
    "reference",
    "favorite",
    "finish",
    "follow",
    "meeting",
    "office",
    "company",
    "money",
    "music",
    "video",
    "photo",
];

pub fn damerau_levenshtein_is_1(a: &str, b: &str) -> bool {
    let va: Vec<char> = a.chars().collect();
    let vb: Vec<char> = b.chars().collect();
    let la = va.len();
    let lb = vb.len();

    if va == vb {
        return false;
    }

    if la == lb + 1 {
        return is_one_deletion(&va, &vb);
    }
    if lb == la + 1 {
        return is_one_deletion(&vb, &va);
    }
    if la == lb {
        if let Some(i) = va.iter().zip(vb.iter()).position(|(x, y)| x != y) {
            if va[i + 1..] == vb[i + 1..] {
                return true;
            }
            if i + 1 < la && va[i] == vb[i + 1] && va[i + 1] == vb[i] && va[i + 2..] == vb[i + 2..]
            {
                return true;
            }
        }
    }
    false
}

fn is_one_deletion(longer: &[char], shorter: &[char]) -> bool {
    let mut i = 0usize;
    let mut j = 0usize;
    let mut skipped = false;
    while i < longer.len() && j < shorter.len() {
        if longer[i] == shorter[j] {
            i += 1;
            j += 1;
        } else if !skipped {
            skipped = true;
            i += 1;
        } else {
            return false;
        }
    }
    true
}

pub fn apply_case_pattern(source: &str, target_lower: &str) -> String {
    let alpha_chars: Vec<char> = source.chars().filter(|c| c.is_alphabetic()).collect();
    if alpha_chars.len() >= 2 && alpha_chars.iter().all(|c| c.is_uppercase()) {
        return target_lower.to_uppercase();
    }
    if source.chars().next().is_some_and(|c| c.is_uppercase()) {
        let mut out = String::with_capacity(target_lower.len());
        let mut chars = target_lower.chars();
        if let Some(first) = chars.next() {
            for uc in first.to_uppercase() {
                out.push(uc);
            }
            out.push_str(chars.as_str());
            return out;
        }
    }
    target_lower.to_string()
}

pub fn adjust_orthography(word: &str, modern_orthography: bool) -> String {
    const PAIRS: &[(&str, &str)] = &[
        ("óa", "oá"),
        ("òa", "oà"),
        ("ỏa", "oả"),
        ("õa", "oã"),
        ("ọa", "oạ"),
        ("úy", "uý"),
        ("ùy", "uỳ"),
        ("ủy", "uỷ"),
        ("ũy", "uỹ"),
        ("ụy", "uỵ"),
    ];
    for &(trad, modn) in PAIRS {
        if modern_orthography {
            if let Some(stem) = word.strip_suffix(trad) {
                if !stem.ends_with('q') {
                    return format!("{stem}{modn}");
                }
            }
        } else if let Some(stem) = word.strip_suffix(modn) {
            if !stem.ends_with('q') {
                return format!("{stem}{trad}");
            }
        }
    }
    word.to_string()
}

fn canonical_vi_lookup(word: &str) -> String {
    adjust_orthography(&word.to_lowercase(), false)
}

fn split_tone_and_toneless(word_lower: &str) -> (Tone, String) {
    let mut tone = Tone::None;
    let mut base_out = String::with_capacity(word_lower.len());
    for ch in word_lower.chars() {
        if let Some((base, t, upper)) = decompose_vowel(ch) {
            if t != Tone::None && tone == Tone::None {
                tone = t;
            }
            base_out.push(compose_vowel(base, Tone::None, upper));
        } else {
            base_out.push(ch);
        }
    }
    (tone, base_out)
}

fn is_vi_edit_distance_1(cur_norm: &str, target_norm: &str) -> bool {
    if damerau_levenshtein_is_1(cur_norm, target_norm) {
        return true;
    }
    let (t1, b1) = split_tone_and_toneless(cur_norm);
    let (t2, b2) = split_tone_and_toneless(target_norm);
    t1 == t2 && damerau_levenshtein_is_1(&b1, &b2)
}

fn qwerty_neighbors(ch: char) -> &'static str {
    match ch.to_ascii_lowercase() {
        'q' => "wa",
        'w' => "qeasd",
        'e' => "wrsdf",
        'r' => "etdfg",
        't' => "ryfgh",
        'y' => "tughj",
        'u' => "yihjk",
        'i' => "uojkl",
        'o' => "ipkl",
        'p' => "ol",
        'a' => "qwsxz",
        's' => "wedxzac",
        'd' => "erfcxs",
        'f' => "rtgvcd",
        'g' => "tyhbvf",
        'h' => "yujnbg",
        'j' => "uikmnh",
        'k' => "iolmj",
        'l' => "opk",
        'z' => "asx",
        'x' => "zsdc",
        'c' => "xdfv",
        'v' => "cfgb",
        'b' => "vghn",
        'n' => "bhjm",
        'm' => "njk",
        _ => "",
    }
}

fn strip_to_ascii_base(ch: char) -> char {
    if let Some((base, _, _)) = decompose_vowel(ch) {
        return base.to_ascii_base();
    }
    match ch.to_ascii_lowercase() {
        'đ' => 'd',
        c => c,
    }
}

fn single_sub_is_qwerty_adjacent(a: &str, b: &str) -> bool {
    let va: Vec<char> = a.chars().collect();
    let vb: Vec<char> = b.chars().collect();
    if va.len() != vb.len() {
        return false;
    }
    let Some(pos) = va.iter().zip(vb.iter()).position(|(x, y)| x != y) else {
        return false;
    };
    if va[pos + 1..] != vb[pos + 1..] {
        return false;
    }
    let ca = strip_to_ascii_base(va[pos]);
    let cb = strip_to_ascii_base(vb[pos]);
    ca == cb || qwerty_neighbors(ca).contains(cb)
}

fn pick_best_candidate<'a>(source_norm: &str, matches: &[&'a str]) -> Option<&'a str> {
    if matches.is_empty() {
        return None;
    }
    if matches.len() == 1 {
        return Some(matches[0]);
    }
    let adj: Vec<&str> = matches
        .iter()
        .copied()
        .filter(|target| single_sub_is_qwerty_adjacent(source_norm, target))
        .collect();
    if adj.len() == 1 {
        Some(adj[0])
    } else {
        None
    }
}

fn is_vi_insert_or_sub_distance_1(cur_norm: &str, target_norm: &str) -> bool {
    let va: Vec<char> = cur_norm.chars().collect();
    let vb: Vec<char> = target_norm.chars().collect();
    // Safety Invariant 1: NEVER delete characters from user input inside missing-letter prediction!
    if va.len() > vb.len() {
        return false;
    }
    if damerau_levenshtein_is_1(cur_norm, target_norm) {
        return true;
    }
    let (t1, b1) = split_tone_and_toneless(cur_norm);
    let (t2, b2) = split_tone_and_toneless(target_norm);
    t1 == t2 && b1.chars().count() <= b2.chars().count() && damerau_levenshtein_is_1(&b1, &b2)
}

pub fn predict_vi_context_word(
    prev_word: Option<&str>,
    word: &str,
    modern_orthography: bool,
) -> Option<String> {
    let prev = prev_word?;
    let cur_len = word.chars().count();
    if cur_len < 2 || word.chars().any(|c| !c.is_alphabetic()) {
        return None;
    }

    let prev_norm = canonical_vi_lookup(prev);
    let cur_norm = canonical_vi_lookup(word);

    // Explicit high-confidence 2-word forward fixes (`so sáng` -> `so sánh`, `chia sẽ` -> `chia sẻ`, ...).
    if let Some(&(_, _, _, fixed_cur)) = VI_TWO_WORD_CONTEXT_FIXES
        .iter()
        .find(|&&(p, c, fp, fc)| p == prev_norm && c == cur_norm && p == fp && c != fc)
    {
        let aligned = adjust_orthography(fixed_cur, modern_orthography);
        return Some(apply_case_pattern(word, &aligned));
    }

    // Safety Invariant 1: never alter known English / IT words or chat abbreviations.
    let cur_ascii = word.to_ascii_lowercase();
    if is_known_english_word(&cur_ascii)
        || is_it_keyword(&cur_ascii)
        || is_fst_english_word(&cur_ascii)
        || is_protected_chat_abbrev(&cur_norm)
    {
        return None;
    }

    if VI_BIGRAMS
        .iter()
        .any(|&(p, n)| p == prev_norm && n == cur_norm)
    {
        return None;
    }

    let mut matches: Vec<&str> = Vec::new();
    for &(p, target) in VI_BIGRAMS {
        if p == prev_norm && is_vi_edit_distance_1(&cur_norm, target) && !matches.contains(&target)
        {
            matches.push(target);
        }
    }

    let target = pick_best_candidate(&cur_norm, &matches)?;
    let aligned = adjust_orthography(target, modern_orthography);
    Some(apply_case_pattern(word, &aligned))
}

/// Checks whether `(prev_word, cur_word)` matches a high-confidence 2-word pair where `prev_word`
/// (and optionally `cur_word`) must be corrected retroactively (e.g. `đặt biết` -> `đặc biệt`,
/// `bửa nay` -> `bữa nay`, `sữa lỗi` -> `sửa lỗi`).
pub fn predict_vi_context_pair(
    prev_word: &str,
    cur_word: &str,
    modern_orthography: bool,
) -> Option<(String, String)> {
    let prev_norm = canonical_vi_lookup(prev_word);
    let cur_norm = canonical_vi_lookup(cur_word);
    let &(_, _, fixed_prev, fixed_cur) = VI_TWO_WORD_CONTEXT_FIXES
        .iter()
        .find(|&&(p, c, fp, _)| p == prev_norm && c == cur_norm && p != fp)?;
    let fp = apply_case_pattern(prev_word, &adjust_orthography(fixed_prev, modern_orthography));
    let fc = apply_case_pattern(cur_word, &adjust_orthography(fixed_cur, modern_orthography));
    Some((fp, fc))
}

pub fn predict_vi_missing_letter(word: &str, modern_orthography: bool) -> Option<String> {
    if word.chars().count() < 3 || word.chars().any(|c| !c.is_alphabetic()) {
        return None;
    }
    let cur_ascii = word.to_ascii_lowercase();
    // Safety Invariant 1: NEVER delete or mutate known English/IT dictionary words or chat abbreviations.
    if is_known_english_word(&cur_ascii)
        || is_it_keyword(&cur_ascii)
        || is_en_mode_protected_word(&cur_ascii)
        || is_fst_english_word(&cur_ascii)
    {
        return None;
    }
    let cur_norm = canonical_vi_lookup(word);
    if is_protected_chat_abbrev(&cur_norm) || VI_FREQ_SYLLABLES.contains(&cur_norm.as_str()) {
        return None;
    }

    let mut matches: Vec<&str> = Vec::new();
    for &target in VI_FREQ_SYLLABLES {
        if is_vi_insert_or_sub_distance_1(&cur_norm, target) && !matches.contains(&target) {
            matches.push(target);
        }
    }

    let target = pick_best_candidate(&cur_norm, &matches)?;
    let aligned = adjust_orthography(target, modern_orthography);
    Some(apply_case_pattern(word, &aligned))
}

pub fn predict_vi_nonword_typo(word: &str, modern_orthography: bool) -> Option<String> {
    if word.is_empty() || word.chars().any(|c| !c.is_alphabetic()) {
        return None;
    }
    let cur_ascii = word.to_ascii_lowercase();
    if is_known_english_word(&cur_ascii)
        || is_it_keyword(&cur_ascii)
        || is_fst_english_word(&cur_ascii)
    {
        return None;
    }
    let cur_norm = canonical_vi_lookup(word);
    if is_protected_chat_abbrev(&cur_norm) {
        return None;
    }
    let (_, target) = VI_NONWORD_TYPOS
        .iter()
        .find(|&&(typo, _)| typo == cur_norm)?;
    let aligned = adjust_orthography(target, modern_orthography);
    Some(apply_case_pattern(word, &aligned))
}

pub fn predict_en_typo(raw: &str) -> Option<String> {
    if raw.len() < 5 || !raw.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    if raw.len() <= 5 && raw.bytes().all(|b| b.is_ascii_uppercase()) {
        return None;
    }

    let lower = raw.to_ascii_lowercase();
    if EN_TECH_DICT.contains(&lower.as_str()) || is_en_mode_protected_word(&lower) {
        return None;
    }

    let mut matches: Vec<&str> = Vec::new();
    for &target in EN_TECH_DICT {
        if damerau_levenshtein_is_1(&lower, target) && !matches.contains(&target) {
            matches.push(target);
        }
    }

    let target = pick_best_candidate(&lower, &matches)?;
    Some(apply_case_pattern(raw, target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damerau_levenshtein_cases() {
        assert!(damerau_levenshtein_is_1("hóa", "khóa"));
        assert!(damerau_levenshtein_is_1("khôg", "không"));
        assert!(damerau_levenshtein_is_1("unikley", "unikey"));
        assert!(damerau_levenshtein_is_1("githbu", "github"));
        assert!(!damerau_levenshtein_is_1("unikey", "unikey"));
        assert!(!damerau_levenshtein_is_1("abc", "abcdef"));
    }

    #[test]
    fn vi_bigram_context_fixes_missing_letter_without_breaking_valid_phrases() {
        assert_eq!(
            predict_vi_context_word(Some("chìa"), "hóa", false).as_deref(),
            Some("khóa")
        );
        assert_eq!(
            predict_vi_context_word(Some("Chìa"), "hoá", true).as_deref(),
            Some("khoá")
        );
        assert_eq!(
            predict_vi_context_word(Some("mật"), "hẩu", false).as_deref(),
            Some("khẩu")
        );
        assert_eq!(
            predict_vi_context_word(Some("văn"), "hóa", false),
            None
        );
        assert_eq!(
            predict_vi_context_word(Some("tự"), "động", false),
            None
        );
    }

    #[test]
    fn vi_invalid_syllable_missing_letter_repair() {
        assert_eq!(
            predict_vi_missing_letter("khôg", false).as_deref(),
            Some("không")
        );
        assert_eq!(
            predict_vi_missing_letter("Ngườ", false).as_deref(),
            Some("Người")
        );
    }

    #[test]
    fn vi_nonword_typo_fixes_viec_raat_hoac_and_preserves_case() {
        assert_eq!(
            predict_vi_nonword_typo("viếc", false).as_deref(),
            Some("viết")
        );
        assert_eq!(
            predict_vi_nonword_typo("Viếc", false).as_deref(),
            Some("Viết")
        );
        assert_eq!(
            predict_vi_nonword_typo("raát", false).as_deref(),
            Some("rất")
        );
        assert_eq!(
            predict_vi_nonword_typo("hoạc", false).as_deref(),
            Some("hoặc")
        );
        assert_eq!(predict_vi_nonword_typo("viết", false), None);
    }

    #[test]
    fn en_fuzzy_typo_fixes_unikley_and_preserves_case() {
        assert_eq!(predict_en_typo("unikley").as_deref(), Some("unikey"));
        assert_eq!(predict_en_typo("evryone").as_deref(), Some("everyone"));
        assert_eq!(predict_en_typo("Unikley").as_deref(), Some("Unikey"));
        assert_eq!(predict_en_typo("UNIKLEY").as_deref(), Some("UNIKEY"));
        assert_eq!(predict_en_typo("githbu").as_deref(), Some("github"));
        assert_eq!(predict_en_typo("github"), None);
        assert_eq!(predict_en_typo("HTTPS"), None);
    }
}
