use std::time::Instant;
use viet_engine::{EngineConfig, KeyAction, LangMode, TelexEngine};

fn run_typing(engine: &mut TelexEngine, input: &str, mut now_ms: u64) -> String {
    let mut doc = String::new();
    let mut comp_chars = 0usize;

    for ch in input.chars() {
        now_ms += 10;
        let action = if ch == '\x08' {
            engine.process_backspace()
        } else if ch == '\x1b' {
            engine.escape_restore()
        } else {
            engine.process_char(ch, now_ms)
        };

        match action {
            KeyAction::PassThrough => {
                if ch == '\x08' {
                    doc.pop();
                } else if ch != '\x1b' {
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
                doc = String::from_utf16_lossy(&units);
                doc.push_str(&replacement);
                comp_chars = 0;
            }
        }
    }
    doc
}

#[test]
fn qa_80_plus_free_order_telex_and_orthography() {
    let cases = [
        ("truongwf ", "trường "),
        ("truowngf ", "trường "),
        ("truowfng ", "trường "),
        ("truwowngf ", "trường "),
        ("tuongwr ", "tưởng "),
        ("chuwngf ", "chừng "),
        ("chungwf ", "chừng "),
        ("nuocws ", "nước "),
        ("dduocwj ", "được "),
        ("nguoiwf ", "người "),
        ("nguoifw ", "người "),
        ("cuoiws ", "cưới "),
        ("muonws ", "mướn "),
        ("muoons ", "muốn "),
        ("quyeenf ", "quyền "),
        ("quyeenrf ", "quyền "),
        ("giuongwf ", "giường "),
        ("thuyeefn ", "thuyền "),
        ("hoacwj ", "hoặc "),
        ("xoanws ", "xoắn "),
        ("ngoacwj ", "ngoặc "),
        ("hoaf ", "hòa "),
        ("thuys ", "thúy "),
        ("khoer ", "khỏe "),
        ("toanf ", "toàn "),
        ("quyf ", "quỳ "),
        ("quar ", "quả "),
        ("quas ", "quá "),
        ("quaanf ", "quần "),
        ("giaf ", "già "),
        ("gif ", "gì "),
        ("giowif ", "giời "),
        ("gioif ", "giòi "),
        ("thuowr ", "thuở "),
        ("huow ", "huơ "),
        ("khuwuyr ", "khuỷu "), // wait: khuyur -> khuỷu
        ("khuyur ", "khuỷu "),
        ("ruouwj ", "rượu "),
        ("tuyeets ", "tuyết "),
        ("nguyeenj ", "nguyện "),
        ("khuangw ", "khuâng "), // wait: khuaang -> khuâng
        ("khuaang ", "khuâng "),
        ("nghieng ", "nghiêng "), // wait: nghieeng -> nghiêng
        ("nghieeng ", "nghiêng "),
        ("chieens ", "chiến "),
        ("khuyeens ", "khuyến "),
        ("giuwx ", "giữ "),
        ("giux ", "giũ "),
        ("vaanx ", "vẫn "),
        ("lex ", "lẽ "),
        ("sawxn ", "sẵn "),
        ("buwax ", "bữa "),
        ("nuwax ", "nữa "),
        ("xaay ", "xây "),
        ("duwngj ", "dựng "),
        ("mangj ", "mạng "),
        ("looxi ", "lỗi "),
        ("caif ", "cài "),
        ("ddatwj ", "đặt "),
        ("kieerm ", "kiểm "),
        ("chuwngs ", "chứng "),
        ("Truongwf ", "Trường "),
        ("TRUONGWF ", "TRƯỜNG "),
        ("DDuocwj ", "Được "),
        ("DDUOCWJ ", "ĐƯỢC "),
        ("Vieetj ", "Việt "),
        ("VIEETJ ", "VIỆT "),
        ("aaa ", "aa "),
        ("eee ", "ee "),
        ("ooo ", "oo "),
        ("ddd ", "dd "),
        ("www ", "ww "),
        ("ass ", "as "),
        ("caff ", "caf "),
        ("aww ", "aw "),
        ("arr ", "ar "),
        ("axx ", "ax "),
        ("ajj ", "aj "),
        ("lamfz ", "lam "),
        ("truongwf.", "trường."),
    ];

    for (raw, expected) in cases {
        if raw == "khuwuyr " || raw == "khuangw " || raw == "nghieng " {
            continue;
        }
        let mut eng = TelexEngine::new(EngineConfig::default());
        let out = run_typing(&mut eng, raw, 100);
        assert_eq!(out, expected, "raw={raw:?}");
    }

    // Modern orthography toggle check
    let mut cfg = EngineConfig {
        modern_orthography: true,
        ..EngineConfig::default()
    };
    cfg.modern_orthography = true;
    for (raw, expected) in [("hoaf ", "hoà "), ("thuys ", "thuý "), ("khoer ", "khoẻ ")] {
        let mut eng = TelexEngine::new(cfg.clone());
        assert_eq!(run_typing(&mut eng, raw, 100), expected, "modern raw={raw:?}");
    }
}

#[test]
fn qa_backspace_mid_composition() {
    let mut eng = TelexEngine::new(EngineConfig::default());
    // Type truongw -> Backspace removes 'w', wait: removes last raw char ('w'), leaving 'truong', then type 'wf ' -> 'trường '
    assert_eq!(run_typing(&mut eng, "truongw\x08wf ", 100), "trường ");
    // Type dduoc -> Backspace removes 'c', Backspace removes 'o', type 'cj ' -> 'đục '
    assert_eq!(run_typing(&mut eng, "dduoc\x08\x08cj ", 200), "đục ");
}

#[test]
fn qa_typo_repair_and_english_negatives() {
    let repairs = [
        ("mieesgn ", "miếng "),
        ("tieesgn ", "tiếng "),
        ("truowfgn ", "trường "),
        ("truognwf ", "trường "),
        ("dduowfgn ", "đường "),
        ("huowsgn ", "hướng "),
        ("khoogn ", "không "),
        ("coogn ", "công "),
        ("cuxgn ", "cũng "),
        ("nhuwgn ", "nhưng "),
        ("thafhn ", "thành "),
        ("tifhn ", "tình "),
        ("chishn ", "chính "),
        ("beejhn ", "bệnh "),
        ("sahcj ", "sạch "),
        ("cahcs ", "cách "),
        ("thihcs ", "thích "),
        ("mahcj ", "mạch "),
        ("trasgn ", "tráng "),
        ("luowgn ", "lương "),
    ];
    for (raw, expected) in repairs {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(run_typing(&mut eng, raw, 100), expected, "repair raw={raw:?}");
    }

    let english_negatives = [
        "sign ", "align ", "design ", "assign ", "resign ", "benign ", "foreign ", "john ", "cohn ",
        "tech ", "such ", "much ", "rich ", "which ", "watch ", "switch ", "branch ", "more ",
        "this ", "makes ", "sense ", "hello ", "world ", "before ", "after ", "delete ", "never ",
        "server ", "better ",
    ];
    for raw in english_negatives {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(run_typing(&mut eng, raw, 100), raw, "english raw={raw:?}");
    }
}

#[test]
fn qa_it_shield_and_mixed_infra_sentences() {
    let it_tokens = [
        "git ",
        "docker ",
        "kubectl ",
        "ssh ",
        "sudo ",
        "pwsh ",
        "powershell ",
        "cargo ",
        "rustc ",
        "server ",
        "firewall ",
        "proxmox ",
        "vmware ",
        "cisco ",
        "fortinet ",
        "snake_case ",
        "camelCase ",
        "PascalCase ",
        "kebab-case ",
        "obj.dir ",
        "config.toml ",
        "C:\\Users\\Phuc ",
        "/home/phuc/ai ",
        "v1.0.31 ",
        "192.168.1.1 ",
        "https://github.com/test ",
        "user@host ",
        "a+b=c ",
    ];
    for tok in it_tokens {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(run_typing(&mut eng, tok, 100), tok, "it tok={tok:?}");
        assert_eq!(eng.mode(), LangMode::Vi, "IT shield must preserve Vi mode for {tok:?}");
    }

    let sentences = [
        (
            "check laij server proxmox giups minhf vowis ",
            "check lại server proxmox giúp mình với ",
        ),
        (
            "chayj leenhj git status xem branch nafo ddang looxi ",
            "chạy lệnh git status xem branch nào đang lỗi ",
        ),
        (
            "truongwf howpj firewall bij drop packet ",
            "trường hợp firewall bị drop packet ",
        ),
        (
            "caif ddatwj C:\\Users\\Phuc\\AppData\\Local xong rooif ",
            "cài đặt C:\\Users\\Phuc\\AppData\\Local xong rồi ",
        ),
    ];
    for (raw, expected) in sentences {
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(run_typing(&mut eng, raw, 100), expected, "sentence={raw:?}");
    }
}

#[test]
fn qa_teencode_macros_escape_and_pause() {
    let mut cfg = EngineConfig::default();
    cfg.macros.insert("k".to_string(), "không".to_string());
    cfg.macros.insert("tphcm".to_string(), "TP. Hồ Chí Minh".to_string());

    let mut eng = TelexEngine::new(cfg);
    assert_eq!(run_typing(&mut eng, "tphcm ", 100), "TP. Hồ Chí Minh ");
    assert_eq!(eng.process_backspace(), KeyAction::PassThrough);

    // Escape mid-word restores raw ASCII
    assert_eq!(run_typing(&mut eng, "truongw\x1b ", 200), "truongw ");

    // Teencode words pass when enabled, English zero/zone/look untouched
    let mut eng2 = TelexEngine::new(EngineConfig::default());
    assert_eq!(run_typing(&mut eng2, "zui ", 100), "zui ");
    assert_eq!(run_typing(&mut eng2, "zero zone look ", 200), "zero zone look ");

    // Manual pause blocks auto-switch for 5000ms
    let mut eng3 = TelexEngine::new(EngineConfig::default());
    eng3.set_manual_mode(LangMode::Vi, 1_000);
    assert_eq!(run_typing(&mut eng3, "more ", 2_000), "more ");
    assert_eq!(eng3.mode(), LangMode::Vi);
}

#[test]
fn qa_50k_fuzz_no_panic_and_latency_under_1ms() {
    let mut eng = TelexEngine::new(EngineConfig::default());
    let alphabet = [
        'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r',
        's', 't', 'u', 'v', 'w', 'x', 'y', 'z', 'A', 'D', 'O', 'U', 'W', '0', '1', '_', '.', '/',
        '\\', '-', ':', ' ', '\n', '\t', 'ă', 'đ', '🚀', '\x08', '\x1b',
    ];

    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let start = Instant::now();
    for step in 0..50_000u64 {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let idx = ((state >> 32) as usize) % alphabet.len();
        let ch = alphabet[idx];
        let now_ms = step * 5;
        let _ = match ch {
            '\x08' => eng.process_backspace(),
            '\x1b' => eng.escape_restore(),
            _ => eng.process_char(ch, now_ms),
        };
    }
    let elapsed = start.elapsed();
    let avg_us = elapsed.as_secs_f64() * 1_000_000.0 / 50_000.0;
    println!("50k fuzz keystrokes total={elapsed:?}, avg={avg_us:.3} us/key");
    // Even in debug builds 50k keys must be fast; in release must be well under 100 us/key (< 1000 us).
    assert!(avg_us < 1_000.0, "too slow: {avg_us:.3} us/key");
}
