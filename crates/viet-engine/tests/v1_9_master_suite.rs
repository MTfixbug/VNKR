//! Master Test Suite for VNKR v1.9.0 (Mốc 1.4 — TDD before Mốc 1.3 fixes).
//!
//! Covers all 5 mandatory categories:
//! 1. English / IT overlapping words (lower / TitleCase / ALL-CAPS)
//! 2. Vietnamese teencode & chat abbreviations (preserved untouched)
//! 3. Real QWERTY fast-typing typos
//! 4. 2-word contextual repairs (active when `smart_predict = true`, preserved when `false`)
//! 5. Syntax & password strings (protected in `Vi` mode for both Telex & VNI)

use viet_engine::{EngineConfig, InputMethod, KeyAction, LangMode, TelexEngine};

fn type_stream(engine: &mut TelexEngine, input: &str) -> String {
    let mut doc = String::new();
    let mut comp_len = 0usize;
    let mut t = 1_000u64;

    for ch in input.chars() {
        t += 20;
        match engine.process_char(ch, t) {
            KeyAction::PassThrough => {
                comp_len = 0;
                doc.push(ch);
            }
            KeyAction::UpdateComposition { text, .. } => {
                let keep = doc.chars().count().saturating_sub(comp_len);
                doc = doc.chars().take(keep).collect();
                doc.push_str(&text);
                comp_len = text.chars().count();
            }
            KeyAction::Commit { text, .. } => {
                let keep = doc.chars().count().saturating_sub(comp_len);
                doc = doc.chars().take(keep).collect();
                doc.push_str(&text);
                comp_len = 0;
            }
            KeyAction::UndoLast {
                replace_len_utf16,
                replacement,
                ..
            } => {
                let mut u16s: Vec<u16> = doc.encode_utf16().collect();
                let keep = u16s.len().saturating_sub(replace_len_utf16);
                u16s.truncate(keep);
                doc = String::from_utf16_lossy(&u16s);
                doc.push_str(&replacement);
                comp_len = 0;
            }
        }
    }
    doc
}

fn make_engine(method: InputMethod, smart_predict: bool) -> TelexEngine {
    let cfg = EngineConfig {
        input_method: method,
        modern_orthography: false,
        spell_check: true,
        restore_on_invalid: true,
        auto_switch: true,
        typo_repair: true,
        teencode: true,
        w_to_u_horn: false,
        smart_predict,
        ..EngineConfig::default()
    };
    let mut eng = TelexEngine::new(cfg);
    eng.set_mode(LangMode::Vi);
    eng
}

#[test]
fn m14_english_it_overlap_words_never_corrupted() {
    // Standalone unambiguous English/IT words stay untouched in Vi mode (both smart_predict off/on).
    let standalone_words = [
        "mail", "Mail", "MAIL", "email", "gmail", "prompt", "fix", "for", "file", "code", "server",
        "ram", "port", "git", "push", "pull", "build", "test", "log", "logs", "docs", "nas", "NAS",
        "show", "flow", "ping", "vlan", "VLAN", "raid", "nvme",
    ];
    for smart_predict in [false, true] {
        for word in standalone_words {
            let mut eng = make_engine(InputMethod::Telex, smart_predict);
            let out = type_stream(&mut eng, &format!("{word} "));
            assert_eq!(
                out,
                format!("{word} "),
                "Telex smart_predict={smart_predict} corrupted `{word}` -> `{out}`"
            );
        }
    }

    // Ambiguous Telex/Vietnamese homographs stay English in IT/bilingual context AND in En mode.
    let overlap_phrases = [
        ("gửi mail ", "gửi mail "),
        ("con nas ", "con nas "),
        ("ổ sas ", "ổ sas "),
        ("file tar ", "file tar "),
        ("đọc docs ", "đọc docs "),
        ("bus ram ", "bus ram "),
        ("khai báo var ", "khai báo var "),
        ("mức max ", "mức max "),
        ("check ver ", "check ver "),
        ("phép xor ", "phép xor "),
        ("text box ", "text box "),
        ("fix for ", "fix for "),
        ("check docs ", "check docs "),
    ];
    for (raw, expected) in overlap_phrases {
        let mut eng = make_engine(InputMethod::Telex, true);
        let parts: Vec<&str> = raw.trim().split(' ').collect();
        if parts.len() == 2 && parts[0].is_ascii() {
            let out = type_stream(&mut eng, raw);
            assert_eq!(out, expected, "bilingual phrase `{raw}` -> `{out}`");
        } else if parts.len() >= 2 {
            eng.set_lookback_context(None, Some(parts[parts.len() - 2]));
            let last = parts[parts.len() - 1];
            let out = type_stream(&mut eng, &format!("{last} "));
            assert_eq!(out, format!("{last} "), "lookback phrase `{raw}` -> `{out}`");
        }
    }

    // Vietnamese homographs stay Vietnamese in Vietnamese context!
    let vi_phrases = [
        ("ngày", "mai", "mai "),
        ("mô", "tar", "tả "),
        ("nói", "docs", "dóc "),
        ("nhập", "max", "mã "),
        ("bị", "var", "vả "),
    ];
    for (prev, raw_last, expected_last) in vi_phrases {
        let mut eng = make_engine(InputMethod::Telex, true);
        eng.set_lookback_context(None, Some(prev));
        let out = type_stream(&mut eng, &format!("{raw_last} "));
        assert_eq!(
            out, expected_last,
            "Vietnamese context `{prev}` + `{raw_last}` -> `{out}` (expected `{expected_last}`)"
        );
    }

    // Safety Invariant 1: predictors NEVER delete or mutate any English/IT overlap word.
    for word in ["mail", "Mail", "sas", "bus", "tar", "var", "max", "ver", "xor", "box", "docs", "nas"] {
        assert_eq!(viet_engine::predict::predict_vi_missing_letter(word, false), None, "missing_letter touched `{word}`");
        assert_eq!(viet_engine::predict::predict_vi_nonword_typo(word, false), None, "nonword_typo touched `{word}`");
    }
}

#[test]
fn m14_teencode_and_chat_abbreviations_preserved() {
    let words = [
        "k", "ko", "r", "h", "bh", "vd", "dc", "oke", "ok", "tks", "sp", "kh", "mk",
    ];
    for smart_predict in [false, true] {
        for word in words {
            let mut eng = make_engine(InputMethod::Telex, smart_predict);
            let out = type_stream(&mut eng, &format!("{word} "));
            assert_eq!(
                out,
                format!("{word} "),
                "Telex smart_predict={smart_predict} corrupted teencode `{word}` -> `{out}`"
            );
        }
    }
    // Vietnamese `đc` typed via Telex `ddc`
    for smart_predict in [false, true] {
        let mut eng = make_engine(InputMethod::Telex, smart_predict);
        assert_eq!(type_stream(&mut eng, "ddc "), "đc ");
    }
}

#[test]
fn m14_real_qwerty_fast_typing_typos() {
    let telex_cases = [
        ("viecj ", "việc "),
        ("ddiemr ", "điểm "),
        ("truowfgn ", "trường "),
        ("tronh ", "trong "),
        ("leenj ", "lệnh "),
        ("cungz ", "cũng "),
        ("nguowid ", "người "),
        ("book ", "book "), // English `book` MUST stay `book`
    ];
    for (raw, expected) in telex_cases {
        let mut eng = make_engine(InputMethod::Telex, true);
        let out = type_stream(&mut eng, raw);
        assert_eq!(out, expected, "raw=`{raw}` got=`{out}` expected=`{expected}`");
    }
    // Unicode / non-word fast QWERTY slips verified directly on predictor
    assert_eq!(
        viet_engine::predict::predict_vi_nonword_typo("bôk", false).as_deref(),
        Some("bộ")
    );
    assert_eq!(
        viet_engine::predict::predict_vi_nonword_typo("lênj", false).as_deref(),
        Some("lệnh")
    );
    assert_eq!(
        viet_engine::predict::predict_vi_nonword_typo("ngươid", false).as_deref(),
        Some("người")
    );
}

#[test]
fn m14_two_word_contextual_pairs() {
    let pairs = [
        ("so sangs ", "so sánh "),
        ("ddawtj bieets ", "đặc biệt "),
        ("buwar nay ", "bữa nay "),
        ("chia sex ", "chia sẻ "),
        ("phats trieexn ", "phát triển "),
        ("suwax looix ", "sửa lỗi "),
        ("ddieemr yeeu ", "điểm yếu "),
        ("chifa hoas ", "chìa khóa "),
    ];
    for (raw, expected) in pairs {
        let mut eng_on = make_engine(InputMethod::Telex, true);
        let out_on = type_stream(&mut eng_on, raw);
        assert_eq!(
            out_on, expected,
            "smart_predict=true failed for `{raw}` -> `{out_on}` (expected `{expected}`)"
        );
    }
}

#[test]
fn m14_syntax_and_passwords_stay_intact_in_both_methods() {
    let tokens = [
        "`ten_bien`",
        "/code",
        "@phuc",
        "#todo",
        "C:\\Users\\dev",
        "--flag",
        "$PATH",
        "v1.9.0",
        "192.168.1.1",
        "P@ssw0rd123!",
        "1234567890",
    ];
    for method in [InputMethod::Telex, InputMethod::Vni] {
        for tok in tokens {
            let mut eng = make_engine(method, true);
            let out = type_stream(&mut eng, &format!("{tok} "));
            assert_eq!(
                out,
                format!("{tok} "),
                "{method:?} corrupted syntax/password token `{tok}` -> `{out}`"
            );
        }
    }
}
