use viet_engine::{CommitReason, EngineConfig, KeyAction, LangMode, TelexEngine};

fn type_seq(engine: &mut TelexEngine, input: &str, now_ms: u64) -> String {
    let mut doc = String::new();
    let mut comp_len_chars = 0usize;

    for ch in input.chars() {
        match engine.process_char(ch, now_ms) {
            KeyAction::PassThrough => {
                comp_len_chars = 0;
                doc.push(ch);
            }
            KeyAction::UpdateComposition { text, .. } => {
                let keep = doc.chars().count().saturating_sub(comp_len_chars);
                doc = doc.chars().take(keep).collect();
                doc.push_str(&text);
                comp_len_chars = text.chars().count();
            }
            KeyAction::Commit { text, .. } => {
                let keep = doc.chars().count().saturating_sub(comp_len_chars);
                doc = doc.chars().take(keep).collect();
                doc.push_str(&text);
                comp_len_chars = 0;
            }
            KeyAction::UndoLast {
                replace_len_utf16,
                replacement,
                ..
            } => {
                let mut utf16_units: Vec<u16> = doc.encode_utf16().collect();
                let new_len = utf16_units.len().saturating_sub(replace_len_utf16);
                utf16_units.truncate(new_len);
                doc = String::from_utf16_lossy(&utf16_units);
                doc.push_str(&replacement);
                comp_len_chars = 0;
            }
        }
    }
    doc
}

#[test]
fn double_consonant_and_double_s_english_words_untouched_in_vi_mode() {
    let words = [
        "uses", "cases", "lists", "hosts", "posts", "tasks", "disks", "systems", "results",
        "requests", "servers", "resets", "statuses", "responses", "exists", "classes",
        "business", "express", "progress", "coffee", "effect", "effort", "buffers", "offered",
        "offers", "mirrors", "correct", "current", "tomorrow", "arrays",
    ];
    for w in words {
        let mut eng = TelexEngine::new(EngineConfig::default());
        let typed = format!("{w} ");
        assert_eq!(type_seq(&mut eng, &typed, 100), typed, "mangled word: {w}");
    }
}

#[test]
fn non_colliding_english_words_untouched_in_vi_mode() {
    let words = [
        "raw", "saw", "law", "core", "cors", "def", "deps", "docs", "ref", "peer", "diet",
        "diets", "piece", "pieces", "toys", "boys", "guys", "books", "hooks", "looks", "cooks",
        "pins",
    ];
    for w in words {
        let mut eng = TelexEngine::new(EngineConfig::default());
        let typed = format!("{w} ");
        assert_eq!(type_seq(&mut eng, &typed, 100), typed, "mangled word: {w}");
    }
}

#[test]
fn colliding_vietnamese_words_still_work_in_vi_and_stay_english_in_en() {
    let vi_cases = [
        ("as", "á"),
        ("been", "bên"),
        ("seen", "sên"),
        ("low", "lơ"),
        ("char", "chả"),
        ("rest", "rét"),
        ("gif", "gì"),
        ("bits", "bít"),
        ("beef", "bề"),
        ("beer", "bể"),
        ("roof", "rồ"),
        ("nor", "nỏ"),
        ("sets", "sét"),
        ("runs", "rún"),
        ("days", "dáy"),
        ("maps", "máp"),
        ("bats", "bát"),
        ("cats", "cát"),
        ("lots", "lót"),
        ("hots", "hót"),
        ("nets", "nét"),
    ];

    for (raw, expected) in vi_cases {
        let mut eng = TelexEngine::new(EngineConfig::default());
        let out = type_seq(&mut eng, &format!("{raw} "), 100);
        assert_eq!(out, format!("{expected} "), "failed Vi word for `{raw}`");
        assert_eq!(eng.mode(), LangMode::Vi);

        let mut eng_en = TelexEngine::new(EngineConfig::default());
        eng_en.set_mode(LangMode::En);
        let en_out = type_seq(&mut eng_en, &format!("{raw} "), 100);
        assert_eq!(en_out, format!("{raw} "), "hijacked En mode for `{raw}`");
        assert_eq!(eng_en.mode(), LangMode::En);
    }
}

#[test]
fn triphthongs_and_fast_typos_repaired_cleanly() {
    let cases = [
        ("ngoaof", "ngoào"),
        ("ngoaos", "ngoáo"),
        ("khoaof", "khoào"),
        ("ngoeof", "ngoèo"),
        ("viecj", "việc"),
        ("tiecs", "tiếc"),
        ("truongwf", "trường"),
        ("truowgnf", "trường"),
        ("truowfgn", "trường"),
        ("ddiemr", "điểm"),
        ("ddieemr", "điểm"),
        ("nhuwng", "nhưng"),
        ("nhuwgn", "nhưng"),
        ("nhugnw", "nhưng"),
        ("dduwocj", "được"),
        ("dduowcj", "được"),
    ];
    for (raw, expected) in cases {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(
            type_seq(&mut eng, &format!("{raw} "), 100),
            format!("{expected} "),
            "typo/triphthong failed for `{raw}`"
        );
    }
}

#[test]
fn all_caps_preservation() {
    let cases = [
        ("DDIEMR", "ĐIỂM"),
        ("TIENGS", "TIẾNG"),
        ("TRUONGWF", "TRƯỜNG"),
        ("AS", "Á"),
        ("GOX", "GÕ"),
    ];
    for (raw, expected) in cases {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(
            type_seq(&mut eng, &format!("{raw} "), 100),
            format!("{expected} "),
            "ALL-CAPS failed for `{raw}`"
        );
    }
}

#[test]
fn hyphenated_vietnamese_and_it_tokens() {
    let cases = [
        ("hocj-sinh ", "học-sinh "),
        ("Vieetj-Nam ", "Việt-Nam "),
        ("caau-1 ", "câu-1 "),
        ("--raw ", "--raw "),
        (".core ", ".core "),
        ("$var ", "$var "),
        ("#def ", "#def "),
        ("_init ", "_init "),
        ("gofY ", "gofY "),
        ("https://github.com/test/raw ", "https://github.com/test/raw "),
    ];
    for (raw, expected) in cases {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(
            type_seq(&mut eng, raw, 100),
            expected,
            "hyphenated/IT token failed for `{raw}`"
        );
    }
}

#[test]
fn teencode_works_without_breaking_english_words() {
    let teencode_cases = [
        ("zui", "zui"),
        ("zer", "zẻ"),
        ("zaayj", "zậy"),
        ("zieecj", "ziệc"),
        ("dzoo", "dzô"),
        ("ddc", "đc"),
        ("ko", "ko"),
        ("gofy", "gòy"),
        ("rofy", "ròy"),
        ("thiks", "thík"),
        ("hok", "hok"),
    ];
    for (raw, expected) in teencode_cases {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(
            type_seq(&mut eng, &format!("{raw} "), 100),
            format!("{expected} "),
            "teencode failed for `{raw}`"
        );
    }

    for english in ["boy", "toy", "book", "disk"] {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(
            type_seq(&mut eng, &format!("{english} "), 100),
            format!("{english} "),
            "english word `{english}` broken"
        );
    }
}

#[test]
fn config_toggles_macros_method_a_backspace_and_escape() {
    // w_to_u_horn = false disables single-w -> ư
    let mut eng = TelexEngine::new(EngineConfig {
        w_to_u_horn: false,
        ..Default::default()
    });
    assert_eq!(type_seq(&mut eng, "w ", 100), "w ");
    assert_eq!(type_seq(&mut eng, "truowngf ", 100), "trường ");

    // spell_check = false stops restoring invalid Vietnamese syllables
    let mut eng_no_spell = TelexEngine::new(EngineConfig {
        spell_check: false,
        ..Default::default()
    });
    assert_eq!(type_seq(&mut eng_no_spell, "taes ", 100), "táe ");
    let mut eng_spell = TelexEngine::new(EngineConfig::default());
    assert_eq!(type_seq(&mut eng_spell, "taes ", 100), "taes ");

    // Custom pause_auto_secs = 3
    let mut eng_pause = TelexEngine::new(EngineConfig {
        pause_auto_secs: 3,
        ..Default::default()
    });
    eng_pause.set_manual_mode(LangMode::Vi, 1_000);
    assert!(eng_pause.is_auto_switch_paused(3_999));
    assert!(!eng_pause.is_auto_switch_paused(4_000));

    // Macros with `_`, `-`, digits expand even when tokens would look IT-structural
    let mut cfg_macro = EngineConfig::default();
    cfg_macro
        .macros
        .insert("api_url".to_string(), "https://api.example.com".to_string());
    cfg_macro
        .macros
        .insert("v1-ok".to_string(), "Đã xác nhận".to_string());
    let mut eng_macro = TelexEngine::new(cfg_macro);
    assert_eq!(
        type_seq(&mut eng_macro, "api_url v1-ok ", 100),
        "https://api.example.com Đã xác nhận "
    );

    // Method A Backspace after committed word passes through untouched
    assert_eq!(eng_macro.process_backspace(), KeyAction::PassThrough);

    // Esc mid-word restores raw ASCII cleanly
    assert_eq!(type_seq(&mut eng_macro, "vieetj", 200), "việt");
    assert_eq!(
        eng_macro.escape_restore(),
        KeyAction::Commit {
            text: "vieetj".to_string(),
            switch_mode: None,
            reason: CommitReason::ManualEscape,
        }
    );
}

#[test]
fn v152_live_user_paragraph_both_orthographies() {
    let cases = [
        ("zieecj ", "ziệc "),
        ("tiengs ", "tiếng "),
        ("zaayj ", "zậy "),
        (
            "zaayj as royf ddc dzoo ko thiks hok as ",
            "zậy á ròy đc dzô ko thík hok á ",
        ),
        ("chuwx as vaaxn laf as ", "chữ á vẫn là á "),
        ("1 2 3 4 5 6 7 8 9 0 ", "1 2 3 4 5 6 7 8 9 0 "),
        ("1,5,2 ", "1,5,2 "),
        ("345 ", "345 "),
        (
            "truongwf ddaij hocj ngoaij nguwx tin hocj tphcm ddi lafm ",
            "trường đại học ngoại ngữ tin học tphcm đi làm ",
        ),
    ];

    for modern in [false, true] {
        for (raw, expected) in cases {
            let mut eng = TelexEngine::new(EngineConfig {
                modern_orthography: modern,
                ..Default::default()
            });
            assert_eq!(
                type_seq(&mut eng, raw, 100),
                expected,
                "modern_orthography={modern}, raw=`{raw}`"
            );
        }
    }
}
