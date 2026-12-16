use viet_engine::{EngineConfig, KeyAction, LangMode, TelexEngine};

fn run_typing(engine: &mut TelexEngine, input: &str, mut now_ms: u64) -> String {
    let mut doc = String::new();
    let mut comp_chars = 0usize;

    for ch in input.chars() {
        now_ms += 10;
        let action = if ch == '\x08' {
            engine.process_backspace()
        } else {
            engine.process_char(ch, now_ms)
        };

        match action {
            KeyAction::PassThrough => {
                if ch == '\x08' {
                    doc.pop();
                } else {
                    doc.push(ch);
                }
                comp_chars = 0;
            }
            KeyAction::UpdateComposition { text, .. } => {
                let keep = doc.chars().count().saturating_sub(comp_chars);
                doc = doc.chars().take(keep).collect();
                doc.push_str(&text);
                comp_chars = text.chars().count();
            }
            KeyAction::Commit { text, .. } => {
                let keep = doc.chars().count().saturating_sub(comp_chars);
                doc = doc.chars().take(keep).collect();
                doc.push_str(&text);
                comp_chars = 0;
            }
            KeyAction::UndoLast {
                replace_len_utf16,
                replacement,
                ..
            } => {
                let mut units: Vec<u16> = doc.encode_utf16().collect();
                let new_len = units.len().saturating_sub(replace_len_utf16);
                units.truncate(new_len);
                doc = String::from_utf16_lossy(&utf16_units_fix(&units));
                doc.push_str(&replacement);
                comp_chars = 0;
            }
        }
    }
    doc
}

fn utf16_units_fix(units: &[u16]) -> Vec<u16> {
    units.to_vec()
}

#[test]
fn cc_review_qu_gi_and_vowel_edge_cases() {
    let cases = [
        ("quoocs ", "quốc "),
        ("quaanf ", "quần "),
        ("quynhf ", "quỳnh "),
        ("quynhs ", "quýnh "),
        ("quychj ", "quỵch "),
        ("queen ", "quên "),
        ("quetj ", "quẹt "),
        ("gieets ", "giết "),
        ("gieeng ", "giêng "),
        ("giauf ", "giàu "),
        ("giux ", "giũ "),
        ("giuwx ", "giữ "),
        ("gif ", "gì "),
        ("giowf ", "giờ "),
        ("giowif ", "giời "),
        ("luowjn ", "lượn "),
        ("nuowngs ", "nướng "),
        ("ruouwj ", "rượu "),
        ("khuow ", "khuơ "),
        ("thuowr ", "thuở "),
        ("yeens ", "yến "),
        ("yeeu ", "yêu "),
        ("buoonf ", "buồn "),
        ("xuoongs ", "xuống "),
        ("cuoocj ", "cuộc "),
        ("nghieeng ", "nghiêng "),
        // Vi mode must NOT hijack Vietnamese words that collide with English spellings
        ("bacs six ", "bác sĩ "),
        ("anh sex ddi ", "anh sẽ đi "),
        ("taats car ", "tất cả "),
        ("rox nets ", "rõ nét "),
    ];
    for (raw, expected) in cases {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(run_typing(&mut eng, raw, 100), expected, "raw={raw:?}");
    }
}

#[test]
fn cc_review_en_mode_no_hijack_and_ambiguous_words() {
    let mut eng = TelexEngine::new(EngineConfig::default());
    eng.set_mode(LangMode::En);

    let en_sentence = "was wax six sex tax max box mix ox ex ax runs gets sits cuts nets has his gas bus her sir per car bar tar ear air our servers configs commits scripts ";
    assert_eq!(run_typing(&mut eng, en_sentence, 100), en_sentence);
    assert_eq!(eng.mode(), LangMode::En);

    // Short words without Telex transform stay raw & do not switch modes in either direction;
    // in En mode ALL 24 short words stay untouched.
    for amb in [
        "to ", "on ", "in ", "no ", "an ", "me ", "do ", "go ", "so ", "we ", "he ", "at ",
        "it ", "my ", "by ", "up ", "ok ", "hi ",
    ] {
        let mut e_vi = TelexEngine::new(EngineConfig::default());
        assert_eq!(run_typing(&mut e_vi, amb, 100), amb);
        assert_eq!(e_vi.mode(), LangMode::Vi);
    }

    // Standalone 2-letter Telex words (`as`->`á`, `is`->`í`, `or`->`ỏ`, `of`->`ò`, `if`->`ì`, `us`->`ú`)
    // work naturally in Vi mode, while remaining raw in En mode:
    for (raw, vi_expected) in [
        ("as ", "á "),
        ("is ", "í "),
        ("or ", "ỏ "),
        ("of ", "ò "),
        ("if ", "ì "),
        ("us ", "ú "),
    ] {
        let mut e_vi = TelexEngine::new(EngineConfig::default());
        assert_eq!(run_typing(&mut e_vi, raw, 100), vi_expected);
        assert_eq!(e_vi.mode(), LangMode::Vi);
    }

    for amb in [
        "to ", "on ", "in ", "no ", "an ", "me ", "do ", "go ", "so ", "we ", "he ", "at ", "is ",
        "it ", "my ", "by ", "or ", "as ", "of ", "if ", "up ", "us ", "ok ", "hi ",
    ] {
        let mut e_en = TelexEngine::new(EngineConfig::default());
        e_en.set_mode(LangMode::En);
        assert_eq!(run_typing(&mut e_en, amb, 100), amb);
        assert_eq!(e_en.mode(), LangMode::En);
    }

    // Legitimate Vietnamese Telex typed while in En mode STILL switches to Vi
    assert_eq!(run_typing(&mut eng, "truongwf ", 1000), "trường ");
    assert_eq!(eng.mode(), LangMode::Vi);
}
