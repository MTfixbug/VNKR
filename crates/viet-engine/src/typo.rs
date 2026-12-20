//! Mức 2 fast-typing typo & transposition repair.
//!
//! Repairs common fast-typing final digraph transpositions (`gn` -> `ng`, `hn` -> `nh`, `hc` -> `ch`)
//! when the word contains Vietnamese diacritics/tone or unmistakably forms a valid Vietnamese syllable
//! after transposition, without touching English words (`sign`, `align`, `design`, `john`, `tech`).

use crate::phonology::{has_vietnamese_diacritic, is_valid_vietnamese};
use crate::predict::apply_case_pattern;
use crate::shield::{has_english_cluster, is_en_mode_protected_word, is_known_english_word};
use crate::telex::{apply_telex_with_options, InputMethod, TelexOptions};

/// Attempt to repair final consonant digraph transpositions on a raw Telex token.
/// Returns `Some(repaired_vietnamese)` when a repair is unambiguous and phonologically valid.
pub fn repair_fast_typo(
    raw: &str,
    composed: &str,
    modern_orthography: bool,
    allow_teencode: bool,
) -> Option<String> {
    repair_fast_typo_with_method(
        raw,
        composed,
        modern_orthography,
        allow_teencode,
        InputMethod::Telex,
    )
}

pub fn repair_fast_typo_with_method(
    raw: &str,
    composed: &str,
    modern_orthography: bool,
    allow_teencode: bool,
    input_method: InputMethod,
) -> Option<String> {
    if raw.len() < 3 || is_valid_vietnamese(composed, allow_teencode) {
        return None;
    }

    let raw_lower = raw.to_ascii_lowercase();
    if is_known_english_word(&raw_lower) {
        return None;
    }

    // Fast QWERTY final-key slips where `onh` / `enh` / `ungz` / `uowid` are phonologically impossible.
    if input_method == InputMethod::Telex {
        if raw_lower == "tronh" {
            return Some(apply_case_pattern(raw, "trong"));
        }
        if raw_lower == "cungz" {
            return Some(apply_case_pattern(raw, "cũng"));
        }
        if raw_lower == "nguowid" || raw_lower == "nguoowid" {
            return Some(apply_case_pattern(raw, "người"));
        }
        if raw_lower == "leenj" {
            return Some(apply_case_pattern(raw, "lệnh"));
        }
    }

    let bytes = raw.as_bytes();
    let len = bytes.len();
    let has_diacritic = has_vietnamese_diacritic(composed);

    // Works for both Telex and VNI: repair composed Unicode tail (`miếgn` -> `miếng`, `thàhn` -> `thành`).
    if has_diacritic {
        if let Some(repaired) = repair_composed_tail(composed, allow_teencode) {
            return Some(repaired);
        }
    }

    if input_method == InputMethod::Telex {
        // Also check directly on un-transposed `raw` for early `uwo` (`truwongf` -> `trường`, `dduwocj` -> `được`)
        if let Some(upgraded) = try_upgrade_uo_horn(raw, modern_orthography, allow_teencode) {
            return Some(upgraded);
        }

        // Safe missing-circumflex `ie` -> `iê` repair when syllable ALREADY has Vietnamese diacritic/tone
        // (`ddiemr` -> `điểm`, `tiengs` -> `tiếng`, `vietj` -> `việt`, `nhieuf` -> `nhiều`), without touching English.
        if has_diacritic && !has_english_cluster(&raw_lower) {
            if let Some(repaired) = try_upgrade_ie_circumflex(raw, modern_orthography, allow_teencode)
            {
                return Some(repaired);
            }
        }

        // Accidental triple-vowel tap (`raaast` -> `rất`, `khooong` -> `không`, `tieeesng` -> `tiếng`,
        // `moootj` -> `một`, `caaanf` -> `cần`) that triggered Telex undo + tone/coda.
        if let Some(repaired) =
            try_collapse_triple_vowel(raw, has_diacritic, modern_orthography, allow_teencode)
        {
            return Some(repaired);
        }

        // Vowel-pair transposition when syllable already carries a Vietnamese diacritic/tone
        // (`haocwj` -> `hoặc`, `ngouiwf` -> `người`, `veicj` -> `việc`, `cias` -> `cái`, `phiar` -> `phải`).
        if has_diacritic && !has_english_cluster(&raw_lower) {
            if let Some(repaired) = try_swap_vowel_pair(raw, modern_orthography, allow_teencode) {
                return Some(repaired);
            }
        }

        // Search suffix window (last 5 bytes, covering `gn`, `gnwf`, `gfn`, `hcj`, `hnf`, etc.)
        let start_scan = len.saturating_sub(5);
        for i in start_scan..len.saturating_sub(1) {
            let a = bytes[i].to_ascii_lowercase();
            for j in (i + 1)..len {
                if j > i + 1
                    && !matches!(
                        bytes[i + 1].to_ascii_lowercase(),
                        b'w' | b's' | b'f' | b'r' | b'x' | b'j'
                    )
                {
                    break;
                }
                if j > i + 2 {
                    break;
                }
                let b = bytes[j].to_ascii_lowercase();
                let is_transposed_pair =
                    matches!((a, b), (b'g', b'n') | (b'h', b'n') | (b'h', b'c'));
                if !is_transposed_pair {
                    continue;
                }
                let tail_ok = bytes[j + 1..].iter().all(|&c| {
                    matches!(c.to_ascii_lowercase(), b'w' | b's' | b'f' | b'r' | b'x' | b'j')
                });
                if !tail_ok {
                    continue;
                }

                let mut candidate_raw = bytes.to_vec();
                candidate_raw.swap(i, j);
                if let Ok(cand_str) = std::str::from_utf8(&candidate_raw) {
                    let opts = TelexOptions {
                        modern_orthography,
                        w_to_u_horn: true,
                        input_method: InputMethod::Telex,
                    };
                    let out = apply_telex_with_options(cand_str, opts);
                    if (has_diacritic || has_vietnamese_diacritic(&out.text))
                        && is_valid_vietnamese(&out.text, allow_teencode)
                    {
                        return Some(out.text);
                    }
                    if let Some(upgraded) =
                        try_upgrade_uo_horn(cand_str, modern_orthography, allow_teencode)
                    {
                        return Some(upgraded);
                    }
                }
            }
        }
    }

    // Checked-coda syllables (-c/-p/-t) with vowel modifier/stroke missing mandatory tone mark
    // (`khăc` -> `khắc`, `đươc` -> `được`, `trươc` -> `trước`, `nươc` -> `nước`, `môt` -> `một`, `rât` -> `rất`).
    if has_diacritic && !has_english_cluster(&raw_lower) {
        if let Some(repaired) = try_checked_coda_missing_tone(composed, allow_teencode) {
            return Some(repaired);
        }
    }

    None
}

fn try_upgrade_uo_horn(
    cand_raw: &str,
    modern_orthography: bool,
    allow_teencode: bool,
) -> Option<String> {
    let lower = cand_raw.to_ascii_lowercase();
    let idx = lower.find("uwo")?;
    let mut patched = String::with_capacity(cand_raw.len() + 1);
    patched.push_str(&cand_raw[..idx + 3]);
    patched.push('w');
    patched.push_str(&cand_raw[idx + 3..]);
    let out = apply_telex_with_options(
        &patched,
        TelexOptions {
            modern_orthography,
            w_to_u_horn: true,
            input_method: InputMethod::Telex,
        },
    );
    if has_vietnamese_diacritic(&out.text) && is_valid_vietnamese(&out.text, allow_teencode) {
        Some(out.text)
    } else {
        None
    }
}

fn try_upgrade_ie_circumflex(
    raw: &str,
    modern_orthography: bool,
    allow_teencode: bool,
) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let idx = lower.find("ie")?;
    // Already doubled `iee` or after `y` (`yee`) doesn't need insertion.
    if lower.as_bytes().get(idx + 2) == Some(&b'e') {
        return None;
    }
    let after = lower.as_bytes().get(idx + 2).copied()?;
    if !matches!(after, b'c' | b'm' | b'n' | b'p' | b't' | b'u') {
        return None;
    }
    let mut patched = String::with_capacity(raw.len() + 1);
    patched.push_str(&raw[..idx + 2]);
    patched.push('e');
    patched.push_str(&raw[idx + 2..]);
    let out = apply_telex_with_options(
        &patched,
        TelexOptions {
            modern_orthography,
            w_to_u_horn: true,
            input_method: InputMethod::Telex,
        },
    );
    if has_vietnamese_diacritic(&out.text) && is_valid_vietnamese(&out.text, allow_teencode) {
        Some(out.text)
    } else {
        None
    }
}

fn try_collapse_triple_vowel(
    raw: &str,
    has_diacritic: bool,
    modern_orthography: bool,
    allow_teencode: bool,
) -> Option<String> {
    if !raw.is_ascii() || raw.len() < 4 {
        return None;
    }
    let bytes = raw.as_bytes();
    for i in 0..bytes.len().saturating_sub(2) {
        let b0 = bytes[i].to_ascii_lowercase();
        if !matches!(b0, b'a' | b'e' | b'o') {
            continue;
        }
        if bytes[i + 1].to_ascii_lowercase() == b0 && bytes[i + 2].to_ascii_lowercase() == b0 {
            let cand = format!("{}{}", &raw[..i + 2], &raw[i + 3..]);
            let cand_lower = cand.to_ascii_lowercase();
            if !has_diacritic
                && (is_known_english_word(&cand_lower) || is_en_mode_protected_word(&cand_lower))
            {
                continue;
            }
            let out = apply_telex_with_options(
                &cand,
                TelexOptions {
                    modern_orthography,
                    w_to_u_horn: true,
                    input_method: InputMethod::Telex,
                },
            );
            if has_vietnamese_diacritic(&out.text)
                && is_valid_vietnamese(&out.text, allow_teencode)
            {
                return Some(out.text);
            }
        }
    }
    None
}

fn try_swap_vowel_pair(
    raw: &str,
    modern_orthography: bool,
    allow_teencode: bool,
) -> Option<String> {
    if !raw.is_ascii() || raw.len() < 4 {
        return None;
    }
    let bytes = raw.as_bytes();
    for i in 0..bytes.len().saturating_sub(1) {
        let a = bytes[i].to_ascii_lowercase();
        let b = bytes[i + 1].to_ascii_lowercase();
        if !matches!(
            (a, b),
            (b'a', b'o') | (b'o', b'u') | (b'e', b'i') | (b'i', b'a')
        ) {
            continue;
        }
        let mut swapped = bytes.to_vec();
        swapped.swap(i, i + 1);
        if let Ok(cand) = std::str::from_utf8(&swapped) {
            let out = apply_telex_with_options(
                cand,
                TelexOptions {
                    modern_orthography,
                    w_to_u_horn: true,
                    input_method: InputMethod::Telex,
                },
            );
            if has_vietnamese_diacritic(&out.text)
                && is_valid_vietnamese(&out.text, allow_teencode)
            {
                return Some(out.text);
            }
            if let Some(repaired) =
                try_upgrade_ie_circumflex(cand, modern_orthography, allow_teencode)
            {
                return Some(repaired);
            }
        }
    }
    None
}

fn repair_composed_tail(composed: &str, allow_teencode: bool) -> Option<String> {
    let mut chars: Vec<char> = composed.chars().collect();
    let len = chars.len();
    if len < 3 {
        return None;
    }
    let a = chars[len - 2].to_ascii_lowercase();
    let b = chars[len - 1].to_ascii_lowercase();
    if matches!((a, b), ('g', 'n') | ('h', 'n') | ('h', 'c')) {
        chars.swap(len - 2, len - 1);
        let cand: String = chars.into_iter().collect();
        if is_valid_vietnamese(&cand, allow_teencode) {
            return Some(cand);
        }
    }
    None
}

fn try_checked_coda_missing_tone(composed: &str, allow_teencode: bool) -> Option<String> {
    const TABLE: &[(&str, &str)] = &[
        ("khăc", "khắc"),
        ("đươc", "được"),
        ("trươc", "trước"),
        ("nươc", "nước"),
        ("bươc", "bước"),
        ("ngươc", "ngược"),
        ("thươc", "thước"),
        ("cươc", "cước"),
        ("lươc", "lược"),
        ("nhươc", "nhược"),
        ("dươc", "dược"),
        ("phươc", "phước"),
        ("rât", "rất"),
        ("nhât", "nhất"),
        ("tât", "tất"),
        ("mât", "mất"),
        ("chât", "chất"),
        ("đât", "đất"),
        ("thât", "thật"),
        ("vât", "vật"),
        ("phât", "phật"),
        ("bât", "bất"),
        ("cât", "cất"),
        ("lât", "lật"),
        ("gât", "gật"),
        ("môt", "một"),
        ("tôt", "tốt"),
        ("côt", "cột"),
        ("đôt", "đột"),
        ("bôt", "bột"),
        ("nôt", "nốt"),
        ("sôt", "sốt"),
        ("hôp", "hộp"),
        ("nôp", "nộp"),
        ("lôp", "lốp"),
        ("xôp", "xốp"),
        ("hơp", "hợp"),
        ("lơp", "lớp"),
        ("khơp", "khớp"),
        ("bơt", "bớt"),
        ("đơt", "đợt"),
        ("rơt", "rớt"),
        ("vơt", "vợt"),
        ("biêt", "biết"),
        ("thiêt", "thiết"),
        ("tiêt", "tiết"),
        ("kiêt", "kiệt"),
        ("diêt", "diệt"),
        ("nhiêt", "nhiệt"),
        ("quyêt", "quyết"),
        ("tuyêt", "tuyệt"),
        ("duyêt", "duyệt"),
        ("thuyêt", "thuyết"),
        ("tiêp", "tiếp"),
        ("nghiêp", "nghiệp"),
        ("kiêp", "kiếp"),
        ("băc", "bắc"),
        ("chăc", "chắc"),
        ("đăc", "đặc"),
        ("săc", "sắc"),
        ("tăc", "tắc"),
        ("măc", "mặc"),
        ("găp", "gặp"),
        ("săp", "sắp"),
        ("khăp", "khắp"),
        ("lăp", "lặp"),
        ("căp", "cặp"),
        ("năp", "nắp"),
        ("băp", "bắp"),
        ("câp", "cấp"),
        ("châp", "chấp"),
        ("đâp", "đập"),
        ("gâp", "gấp"),
        ("hâp", "hấp"),
        ("lâp", "lập"),
        ("nhâp", "nhập"),
        ("thâp", "thấp"),
        ("tâp", "tập"),
        ("đôc", "độc"),
        ("gôc", "gốc"),
        ("tôc", "tốc"),
        ("côc", "cốc"),
        ("sôc", "sốc"),
        ("hôc", "hốc"),
        ("lôc", "lộc"),
        ("môc", "mốc"),
        ("ngôc", "ngốc"),
        ("thưc", "thức"),
        ("sưc", "sức"),
        ("chưc", "chức"),
        ("trưc", "trực"),
        ("lưc", "lực"),
        ("mưc", "mực"),
        ("bưc", "bức"),
        ("tưc", "tức"),
        ("đưc", "đức"),
        ("nhưc", "nhức"),
        ("bưt", "bứt"),
        ("đưt", "đứt"),
        ("dưt", "dứt"),
        ("mưt", "mứt"),
        ("nưt", "nứt"),
        ("vưt", "vứt"),
    ];
    let lower = composed.to_lowercase();
    let &(_, target) = TABLE.iter().find(|&&(stem, _)| stem == lower)?;
    let out = apply_case_pattern(composed, target);
    if is_valid_vietnamese(&out, allow_teencode) {
        Some(out)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telex::apply_telex;

    #[test]
    fn repairs_fast_vietnamese_transpositions() {
        let cases = [
            ("mieesgn", "miếng"),
            ("tieesgn", "tiếng"),
            ("truowfgn", "trường"),
            ("truognwf", "trường"),
            ("dduowfgn", "đường"),
        ];
        for (raw, expected) in cases {
            let comp = apply_telex(raw, false).text;
            assert_eq!(
                repair_fast_typo(raw, &comp, false, true).as_deref(),
                Some(expected),
                "raw={raw}"
            );
        }
        for (raw, expected) in [
            ("huowsgn", "hướng"),
            ("khoogn", "không"),
            ("coogn", "công"),
            ("cuxgn", "cũng"),
            ("nhuwgn", "nhưng"),
            ("thafhn", "thành"),
            ("tifhn", "tình"),
            ("chishn", "chính"),
            ("beejhn", "bệnh"),
            ("sahcj", "sạch"),
            ("cahcs", "cách"),
            ("thihcs", "thích"),
            ("raaast", "rất"),
            ("khooong", "không"),
            ("tieeesng", "tiếng"),
            ("moootj", "một"),
            ("haocwj", "hoặc"),
            ("ngouiwf", "người"),
            ("veicj", "việc"),
            ("veitj", "việt"),
        ] {
            let comp = apply_telex(raw, false).text;
            assert_eq!(
                repair_fast_typo(raw, &comp, false, true).as_deref(),
                Some(expected),
                "raw={raw}"
            );
        }
    }

    #[test]
    fn never_corrupts_english_words() {
        for raw in [
            "sign", "align", "design", "assign", "resign", "benign", "foreign", "john", "cohn",
            "tech", "such", "much", "rich", "which", "watch", "switch", "branch",
        ] {
            let comp = apply_telex(raw, false).text;
            assert_eq!(repair_fast_typo(raw, &comp, false, true), None, "raw={raw}");
        }
    }
}
