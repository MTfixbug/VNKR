use viet_engine::{EngineConfig, KeyAction, LangMode, TelexEngine};

fn run_typing(engine: &mut TelexEngine, input: &str) -> String {
    let mut doc = String::new();
    let mut comp_len = 0usize;

    for ch in input.chars() {
        match engine.process_char(ch, 0) {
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
            KeyAction::UndoLast { .. } => {}
        }
    }
    doc
}

#[test]
fn smart_predict_is_off_by_default() {
    let cfg = EngineConfig::default();
    assert!(!cfg.smart_predict);

    let mut engine = TelexEngine::new(cfg);
    assert_eq!(run_typing(&mut engine, "chiaf hoas "), "chìa hóa ");

    let mut engine_en = TelexEngine::new(EngineConfig::default());
    engine_en.set_mode(LangMode::En);
    assert_eq!(run_typing(&mut engine_en, "unikley "), "unikley ");
}

#[test]
fn smart_predict_fixes_vi_context_missing_letters_and_preserves_valid_bigrams() {
    let cfg = EngineConfig {
        smart_predict: true,
        ..EngineConfig::default()
    };
    let mut engine = TelexEngine::new(cfg);

    assert_eq!(run_typing(&mut engine, "chiaf hoas "), "chìa khóa ");
    assert_eq!(run_typing(&mut engine, "oor hoas "), "ổ khóa ");
    assert_eq!(run_typing(&mut engine, "mowr hoas "), "mở khóa ");
    assert_eq!(run_typing(&mut engine, "ddieenj thoij "), "điện thoại ");
    assert_eq!(run_typing(&mut engine, "khoog "), "không ");

    // Valid collocations must NOT be corrupted.
    assert_eq!(run_typing(&mut engine, "vawn hoas. "), "văn hóa. ");
    assert_eq!(run_typing(&mut engine, "hoas hocj "), "hóa học ");
}

#[test]
fn smart_predict_fixes_english_typos_in_both_modes() {
    let cfg = EngineConfig {
        smart_predict: true,
        ..EngineConfig::default()
    };

    let mut engine_vi = TelexEngine::new(cfg.clone());
    assert_eq!(run_typing(&mut engine_vi, "unikley "), "unikey ");
    assert_eq!(run_typing(&mut engine_vi, "Unikley "), "Unikey ");
    assert_eq!(run_typing(&mut engine_vi, "githbu "), "github ");

    let mut engine_en = TelexEngine::new(cfg);
    engine_en.set_mode(LangMode::En);
    assert_eq!(run_typing(&mut engine_en, "unikley "), "unikey ");
    assert_eq!(run_typing(&mut engine_en, "passwrod "), "password ");
}
