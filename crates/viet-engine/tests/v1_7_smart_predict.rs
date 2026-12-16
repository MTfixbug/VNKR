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
    assert_eq!(run_typing(&mut engine_en, "evryone "), "everyone ");
}

#[test]
fn v1_7_1_english_live_protection_and_fast_typos() {
    // 1. Live composition of "everyone" must NEVER produce "êvêryon" at any keystroke.
    let mut engine = TelexEngine::new(EngineConfig::default());
    let mut trace = Vec::new();
    for ch in "everyone".chars() {
        if let KeyAction::UpdateComposition { text, .. } = engine.process_char(ch, 0) {
            trace.push(text);
        }
    }
    assert_eq!(
        trace,
        vec![
            "e", "ev", "eve", "ever", "every", "everyo", "everyon", "everyone"
        ]
    );
    assert_eq!(
        engine.commit_boundary(Some(' '), 0),
        KeyAction::Commit {
            text: "everyone ".to_string(),
            switch_mode: None,
            reason: viet_engine::CommitReason::Normal,
        }
    );

    // 2. Multi-word English in Vi mode stays untouched and switches cleanly after 2 words.
    let mut prose = TelexEngine::new(EngineConfig::default());
    assert_eq!(run_typing(&mut prose, "nice to meet you "), "nice to meet you ");
    let mut prose2 = TelexEngine::new(EngineConfig::default());
    assert_eq!(run_typing(&mut prose2, "welcome everyone "), "welcome everyone ");
    let mut prose3 = TelexEngine::new(EngineConfig::default());
    assert_eq!(
        run_typing(&mut prose3, "everything works well "),
        "everything works well "
    );
    let mut prose4 = TelexEngine::new(EngineConfig::default());
    assert_eq!(
        run_typing(&mut prose4, "element component deleted decide download dashboard "),
        "element component deleted decide download dashboard "
    );

    // 3. Fast-typing accidental triple-vowel and vowel-swap repairs work with smart_predict=false.
    let mut vi = TelexEngine::new(EngineConfig::default());
    assert_eq!(run_typing(&mut vi, "raaast "), "rất ");
    assert_eq!(run_typing(&mut vi, "khooong "), "không ");
    assert_eq!(run_typing(&mut vi, "haocwj "), "hoặc ");
    // `vieecs` -> `viếc` is valid phonology, so it only changes when opt-in smart_predict=true.
    assert_eq!(run_typing(&mut vi, "vieecs "), "viếc ");

    // Pure ASCII escapes must stay intact.
    assert_eq!(run_typing(&mut vi, "aaa caff ass www "), "aa caf as ww ");

    // 4. With smart_predict=true, `vieecs` -> `viết`, `hoacj` -> `hoặc`, `evryone` -> `everyone`.
    let smart_cfg = EngineConfig {
        smart_predict: true,
        ..EngineConfig::default()
    };
    let mut smart = TelexEngine::new(smart_cfg);
    assert_eq!(run_typing(&mut smart, "vieecs "), "viết ");
    assert_eq!(run_typing(&mut smart, "hoacj "), "hoặc ");
    assert_eq!(run_typing(&mut smart, "evryone "), "everyone ");
}
