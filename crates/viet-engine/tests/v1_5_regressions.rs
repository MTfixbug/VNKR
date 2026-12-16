use viet_engine::{EngineConfig, KeyAction, LangMode, TelexEngine};

fn run_typing(eng: &mut TelexEngine, input: &str, now_ms: u64) -> String {
    let mut doc = String::new();
    let mut comp_len_chars = 0usize;

    for ch in input.chars() {
        let act = if ch == '\x08' {
            eng.process_backspace()
        } else {
            eng.process_char(ch, now_ms)
        };
        match act {
            KeyAction::PassThrough => {
                comp_len_chars = 0;
                if ch == '\x08' {
                    doc.pop();
                } else {
                    doc.push(ch);
                }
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
            KeyAction::UndoLast { .. } => {
                unreachable!("v1.5 Method A never emits UndoLast on Backspace");
            }
        }
    }
    doc
}

#[test]
fn v15_fixes_as_to_sac_and_english_phrase_context() {
    let mut eng = TelexEngine::new(EngineConfig::default());
    assert_eq!(run_typing(&mut eng, "suwar laij as ", 100), "sửa lại á ");
    assert_eq!(eng.mode(), LangMode::Vi);

    let mut eng_esc = TelexEngine::new(EngineConfig::default());
    assert_eq!(run_typing(&mut eng_esc, "ass ", 100), "as ");

    // Short 2-letter connector `as` in 2+ word English phrase stays English.
    let mut eng_en = TelexEngine::new(EngineConfig::default());
    assert_eq!(
        run_typing(&mut eng_en, "list of servers as backup ", 100),
        "list of servers as backup "
    );
}

#[test]
fn v15_free_order_telex_and_missing_circumflex_repairs() {
    let cases = [
        ("ddiemr ", "điểm "),
        ("ddiemer ", "điểm "),
        ("tiengs ", "tiếng "),
        ("tiengse ", "tiếng "),
        ("vietj ", "việt "),
        ("vietej ", "việt "),
        ("daayd ", "đây "),
        ("ddaya ", "đây "),
        ("daysa ", "dấy "),
        ("toio ", "tôi "),
        ("khongo ", "không "),
        ("cuoocj ", "cuộc "),
        ("ngoefo ", "ngoèo "),
        ("khoefo ", "khoèo "),
        ("thieus ", "thiếu "),
        ("nhieuf ", "nhiều "),
        ("truwongf ", "trường "),
        ("dduwocj ", "được "),
        // Genuine English words with `ie` must stay untouched:
        ("client ", "client "),
        ("friend ", "friend "),
        ("quiet ", "quiet "),
        ("diet ", "diet "),
        ("field ", "field "),
        ("dad ", "dad "),
        ("dead ", "dead "),
        ("did ", "did "),
    ];
    for (raw, expected) in cases {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(run_typing(&mut eng, raw, 100), expected, "raw={raw:?}");
    }
}

#[test]
fn v15_teencode_full_vowels_and_tones() {
    for (raw, expected) in [
        ("ziecej ", "ziệc "),
        ("zaayj ", "zậy "),
        ("zayaj ", "zậy "),
        ("zij ", "zị "),
        ("zowis ", "zới "),
        ("dzeef ", "dzề "),
        ("dzui ", "dzui "),
        ("dzaayj ", "dzậy "),
        ("thiks ", "thík "),
        ("hokj ", "họk "),
        ("ddc ", "đc "),
        ("ddk ", "đk "),
        ("mng ", "mng "),
        ("goyf ", "gòy "),
        ("dzoo ", "dzô "),
    ] {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(run_typing(&mut eng, raw, 100), expected, "raw={raw:?}");
        assert_eq!(eng.mode(), LangMode::Vi, "teencode switched out of Vi on {raw:?}");
    }

    // English collisions surfaced by audit must stay English in Vi mode
    for en in ["boy ", "deeds ", "dodo ", "zoo ", "warning "] {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(run_typing(&mut eng, en, 100), en, "english={en:?}");
    }
}

#[test]
fn v15_mistyped_vietnamese_never_hijacks_mode_to_english() {
    let mut eng = TelexEngine::new(EngineConfig::default());
    let sentence = run_typing(
        &mut eng,
        "xin chafo ddaay laf booj gox tieesng vieejt mowis sex cos nhuwngx ddiemr thieesu sots nho nhor nhuingw chawcs chawsn sex dduowcj khawcs phucj sowms ",
        100,
    );
    assert_eq!(
        sentence,
        "xin chào đây là bộ gõ tiếng việt mới sẽ có những điểm thiếu sót nho nhỏ nhuingw chắc chắn sẽ được khắc phục sớm "
    );
    assert_eq!(eng.mode(), LangMode::Vi);

    // Mid-sentence single English/IT words stay intact WITHOUT permanently flipping mode to En.
    let mut eng2 = TelexEngine::new(EngineConfig::default());
    assert_eq!(
        run_typing(&mut eng2, "tooi muoosn build nos bawfng rust nhes ", 100),
        "tôi muốn build nó bằng rust nhé "
    );
    assert_eq!(eng2.mode(), LangMode::Vi);
}

#[test]
fn v15_w_to_u_horn_toggle_and_english_protection() {
    let mut on_eng = TelexEngine::new(EngineConfig::default());
    assert_eq!(run_typing(&mut on_eng, "w ", 100), "ư ");
    assert_eq!(run_typing(&mut on_eng, "web ", 100), "web ");
    assert_eq!(run_typing(&mut on_eng, "win ", 100), "win ");
    assert_eq!(run_typing(&mut on_eng, "work ", 100), "work ");

    let off_cfg = EngineConfig {
        w_to_u_horn: false,
        ..Default::default()
    };
    let mut off_eng = TelexEngine::new(off_cfg);
    assert_eq!(run_typing(&mut off_eng, "w ", 100), "w ");
    assert_eq!(run_typing(&mut off_eng, "truongwf ", 100), "trường ");
}

#[test]
fn v15_number_row_and_punctuation_stay_intact() {
    let mut eng = TelexEngine::new(EngineConfig::default());
    assert_eq!(
        run_typing(&mut eng, "1234567890 -=[]\\;',./ ", 100),
        "1234567890 -=[]\\;',./ "
    );
    assert_eq!(
        run_typing(&mut eng, "bans 100% gif ddos = 50d ", 100),
        "bán 100% gì đó = 50d "
    );
}
