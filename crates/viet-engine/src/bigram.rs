//! Bilingual Bigram Disambiguator for Vietnamese ↔ English/IT overlap tokens.
//!
//! Resolves ambiguous Telex/ASCII words based on the immediately preceding word:
//! - Keep English: `gửi mail`, `con nas`, `ổ sas`, `file tar`, `đọc docs`, `bus ram`,
//!   `khai báo var`, `mức max`, `check ver`, `phép xor`, `text box`, or after English/IT words.
//! - Force Vietnamese: `ngày mai`, `mô tả`, `nói dóc`, `nhập mã`, `bị vả`.

use crate::fst_dict::is_fst_english_word;
use crate::shield::{is_ambiguous_short_word, is_it_keyword, is_known_english_word};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BilingualDecision {
    None,
    KeepEnglish,
    ForceVietnamese,
}

/// Preceding words that unmistakably mark an overlap word as English/IT.
const EN_CONTEXT_PAIRS: &[(&str, &str)] = &[
    // mail
    ("gửi", "mail"),
    ("nhận", "mail"),
    ("xem", "mail"),
    ("check", "mail"),
    ("hộp", "mail"),
    ("địa", "mail"),
    ("chỉ", "mail"),
    ("qua", "mail"),
    ("email", "mail"),
    // nas
    ("con", "nas"),
    ("ổ", "nas"),
    ("cụm", "nas"),
    ("máy", "nas"),
    ("mount", "nas"),
    ("trên", "nas"),
    ("server", "nas"),
    ("bộ", "nas"),
    // sas
    ("ổ", "sas"),
    ("cáp", "sas"),
    ("chuẩn", "sas"),
    ("card", "sas"),
    ("khay", "sas"),
    ("controller", "sas"),
    ("disk", "sas"),
    ("raid", "sas"),
    // tar
    ("file", "tar"),
    ("gói", "tar"),
    ("nén", "tar"),
    ("bung", "tar"),
    ("mở", "tar"),
    ("giải", "tar"),
    ("lệnh", "tar"),
    ("chạy", "tar"),
    // docs
    ("đọc", "docs"),
    ("xem", "docs"),
    ("trang", "docs"),
    ("viết", "docs"),
    ("bộ", "docs"),
    ("mở", "docs"),
    ("tìm", "docs"),
    ("check", "docs"),
    // bus
    ("khe", "bus"),
    ("mạch", "bus"),
    ("tốc", "bus"),
    ("độ", "bus"),
    ("băng", "bus"),
    ("thông", "bus"),
    ("chuẩn", "bus"),
    ("pci", "bus"),
    ("pcie", "bus"),
    ("system", "bus"),
    ("memory", "bus"),
    // var
    ("báo", "var"),
    ("biến", "var"),
    ("khai", "var"),
    ("thư", "var"),
    ("mục", "var"),
    ("từ", "var"),
    ("khóa", "var"),
    ("env", "var"),
    ("check", "var"),
    // max
    ("mức", "max"),
    ("giá", "max"),
    ("trị", "max"),
    ("đặt", "max"),
    ("set", "max"),
    ("chạm", "max"),
    ("tối", "max"),
    ("giới", "max"),
    // ver
    ("bản", "ver"),
    ("xem", "ver"),
    ("check", "ver"),
    ("lên", "ver"),
    ("đổi", "ver"),
    // xor
    ("phép", "xor"),
    ("toán", "xor"),
    ("cổng", "xor"),
    ("bitwise", "xor"),
    ("mã", "xor"),
    // box
    ("text", "box"),
    ("combo", "box"),
    ("check", "box"),
    ("hộp", "box"),
    ("khung", "box"),
    ("dialog", "box"),
    ("chat", "box"),
    ("search", "box"),
];

/// Preceding words that unmistakably mark an overlap token as Vietnamese.
const VI_CONTEXT_PAIRS: &[(&str, &str)] = &[
    ("ngày", "mai"),
    ("sáng", "mai"),
    ("trưa", "mai"),
    ("chiều", "mai"),
    ("tối", "mai"),
    ("hoa", "mai"),
    ("năm", "mai"),
    ("mô", "tar"),
    ("miêu", "tar"),
    ("diễn", "tar"),
    ("đặc", "tar"),
    ("tự", "tar"),
    ("nói", "docs"),
    ("xạo", "docs"),
    ("bốc", "docs"),
    ("nhập", "max"),
    ("mật", "max"),
    ("giải", "max"),
    ("mẫu", "max"),
    ("hậu", "max"),
    ("tên", "max"),
    ("mã", "max"),
    ("bị", "var"),
    ("ăn", "var"),
    ("cái", "var"),
    ("tát", "var"),
];

/// Words that clearly indicate an English/IT technical lookback context so the NEXT English word
/// (including ambiguous/short words like `for`, `docs`, `sas`, `tar`, `var`, `max`, `ver`, `xor`, `box`)
/// stays English on the very first token!
const STRONG_EN_LOOKBACK_TRIGGERS: &[&str] = &[
    "git", "fix", "deploy", "check", "file", "error", "server", "docker", "cargo", "npm", "pip",
    "python", "sudo", "ssh", "curl", "wget", "grep", "run", "build", "test", "push", "pull",
    "commit", "merge", "branch", "install", "update", "config", "linux", "ubuntu", "windows",
    "powershell", "bash", "cmd", "api", "http", "https", "dns", "tcp", "udp", "vlan", "raid",
    "nvme", "proxmox", "vmware", "cisco", "fortigate", "bus", "text", "combo", "bitwise",
    "controller", "disk", "system", "memory", "kernel", "branch", "rebase", "clone", "status",
];

#[inline]
pub fn is_strong_english_lookback_word(prev_lower: &str) -> bool {
    if STRONG_EN_LOOKBACK_TRIGGERS.contains(&prev_lower) {
        return true;
    }
    if is_it_keyword(prev_lower) {
        return true;
    }
    is_known_english_word(prev_lower) && !is_ambiguous_short_word(prev_lower)
}

/// Evaluate bilingual disambiguation for `raw_lower` given optional preceding word `prev_lower`.
pub fn disambiguate_bilingual(prev_lower: Option<&str>, raw_lower: &str) -> BilingualDecision {
    let Some(prev) = prev_lower else {
        return BilingualDecision::None;
    };
    if prev.is_empty() || raw_lower.is_empty() {
        return BilingualDecision::None;
    }

    if EN_CONTEXT_PAIRS
        .iter()
        .any(|&(p, c)| p == prev && c == raw_lower)
    {
        return BilingualDecision::KeepEnglish;
    }

    if VI_CONTEXT_PAIRS
        .iter()
        .any(|&(p, c)| p == prev && c == raw_lower)
    {
        return BilingualDecision::ForceVietnamese;
    }

    // Lookback English protection: if the preceding word is a genuine English/IT word and the
    // current raw token exists in our FST English/IT dictionary, protect it immediately!
    if is_strong_english_lookback_word(prev)
        && is_fst_english_word(raw_lower)
        && !matches!(raw_lower, "co" | "la" | "ma" | "da" | "de" | "ba" | "ca")
    {
        return BilingualDecision::KeepEnglish;
    }

    BilingualDecision::None
}

/// Retroactive Word-1 bilingual pair fix for phrases where word 1 temporarily received a Vietnamese
/// tone before word 2 disambiguated it (e.g., typing `b-u-s- -r-a-m` gives `bú ram` -> fix to `bus ram`).
pub fn retroactive_bilingual_pair(prev_word: &str, cur_word_lower: &str) -> Option<&'static str> {
    let prev_lower = prev_word.to_lowercase();
    match (prev_lower.as_str(), cur_word_lower) {
        ("bú", "ram") => Some("bus"),
        ("bú", "speed") => Some("bus"),
        ("bú", "clock") => Some("bus"),
        ("bú", "pci") => Some("bus"),
        ("bú", "pcie") => Some("bus"),
        ("sá", "disk") | ("sá", "drive") | ("sá", "ssd") | ("sá", "hdd") => Some("sas"),
        ("tả", "file") | ("tả", "gz") => Some("tar"),
        ("bõ", "shadow") | ("bõ", "model") => Some("box"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bilingual_disambiguation_matches_spec() {
        for (p, c) in [
            ("gửi", "mail"),
            ("con", "nas"),
            ("ổ", "sas"),
            ("file", "tar"),
            ("đọc", "docs"),
            ("báo", "var"),
            ("mức", "max"),
            ("check", "ver"),
            ("phép", "xor"),
            ("text", "box"),
            ("fix", "for"),
            ("check", "docs"),
            ("git", "push"),
        ] {
            assert_eq!(
                disambiguate_bilingual(Some(p), c),
                BilingualDecision::KeepEnglish,
                "expected KeepEnglish for `{p} {c}`"
            );
        }

        for (p, c) in [
            ("ngày", "mai"),
            ("mô", "tar"),
            ("nói", "docs"),
            ("nhập", "max"),
            ("bị", "var"),
        ] {
            assert_eq!(
                disambiguate_bilingual(Some(p), c),
                BilingualDecision::ForceVietnamese,
                "expected ForceVietnamese for `{p} {c}`"
            );
        }
    }
}
