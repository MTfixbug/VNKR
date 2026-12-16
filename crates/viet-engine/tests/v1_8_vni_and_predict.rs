use viet_engine::{EngineConfig, InputMethod, KeyAction, LangMode, TelexEngine};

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
fn v1_8_fast_typing_ia_swap_and_checked_coda_work_without_smart_predict() {
    let mut eng = TelexEngine::new(EngineConfig::default());
    assert_eq!(run_typing(&mut eng, "cias "), "cái ");
    assert_eq!(run_typing(&mut eng, "khawc phucj "), "khắc phục ");
    assert_eq!(run_typing(&mut eng, "dduowc "), "được ");

    // Valid `chia` or `gõi`/`phỉa` must NOT be altered when smart_predict = false.
    assert_eq!(run_typing(&mut eng, "chia "), "chia ");
    assert_eq!(run_typing(&mut eng, "goix "), "gõi ");
    assert_eq!(run_typing(&mut eng, "phiar "), "phỉa ");
}

#[test]
fn v1_8_smart_predict_fixes_diem_yeu_goi_and_tieengs_vieet() {
    let cfg = EngineConfig {
        smart_predict: true,
        ..EngineConfig::default()
    };
    let mut eng = TelexEngine::new(cfg);

    assert_eq!(run_typing(&mut eng, "ddieemr yeeu "), "điểm yếu ");
    assert_eq!(run_typing(&mut eng, "goix "), "gõ ");
    assert_eq!(run_typing(&mut eng, "phiar "), "phải ");
    assert_eq!(run_typing(&mut eng, "tieengs vieet "), "tiếng việt ");
    assert_eq!(run_typing(&mut eng, "vieet "), "viết ");
}

#[test]
fn v1_8_vni_full_sentence_it_shield_and_recompose() {
    let cfg = EngineConfig {
        input_method: InputMethod::Vni,
        ..EngineConfig::default()
    };
    let mut eng = TelexEngine::new(cfg.clone());
    assert_eq!(
        run_typing(
            &mut eng,
            "Xin chao2, d9a6y la2 bo65 go4 tie6ng1 Vie6t5 VNI 123456! "
        ),
        "Xin chào, đây là bộ gõ tiếng Việt VNI 123456! "
    );

    // IT tokens with dots, slashes, digits stay intact in VNI mode.
    let mut it_eng = TelexEngine::new(cfg.clone());
    assert_eq!(
        run_typing(&mut it_eng, "v1.0.31 config.toml https://github.com/MTfixbug/VNKR "),
        "v1.0.31 config.toml https://github.com/MTfixbug/VNKR "
    );

    // Recompose in VNI mode (`sữa` + `3` -> `sửa`).
    let mut rec = TelexEngine::new(cfg);
    assert_eq!(rec.mode(), LangMode::Vi);
    match rec.try_recompose_word("sữa", '3') {
        Some(KeyAction::UpdateComposition { text, .. }) => assert_eq!(text, "sửa"),
        other => panic!("unexpected recompose result: {other:?}"),
    }
}
