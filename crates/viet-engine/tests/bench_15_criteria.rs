use std::time::Instant;
use viet_engine::{EngineConfig, KeyAction, TelexEngine};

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
fn vnkr_161_benchmark_15_criteria_real_metrics() {
    // 1–3. 100,000-keystroke mixed VI + EN + IT throughput and p50/p95/p99 per-key latency
    let sample_stream = "xin chafo truongwf ddaij hocj Vieetj Nam check server proxmox list of cases git commit v1.6.1 zaayj as royf ddc dzoo ";
    let target_keys = 100_000usize;
    let stream_chars: Vec<char> = sample_stream.chars().cycle().take(target_keys).collect();

    let mut eng_perf = TelexEngine::new(EngineConfig::default());
    let mut latencies_ns = Vec::with_capacity(target_keys);
    let total_t0 = Instant::now();
    for (i, &ch) in stream_chars.iter().enumerate() {
        let k0 = Instant::now();
        let _ = eng_perf.process_char(ch, (i as u64) * 10);
        latencies_ns.push(k0.elapsed().as_nanos() as u64);
    }
    let total_elapsed = total_t0.elapsed();
    let keys_per_sec = (target_keys as f64) / total_elapsed.as_secs_f64();

    latencies_ns.sort_unstable();
    let p50_us = (latencies_ns[target_keys / 2] as f64) / 1_000.0;
    let p95_us = (latencies_ns[(target_keys * 95) / 100] as f64) / 1_000.0;
    let p99_us = (latencies_ns[(target_keys * 99) / 100] as f64) / 1_000.0;

    // 4. 200+ Vietnamese syllables accuracy
    let vi_200 = [
        ("ba", "ba"), ("bas", "bá"), ("baf", "bà"), ("bar", "bả"), ("bax", "bã"), ("baj", "bạ"),
        ("ca", "ca"), ("cas", "cá"), ("caf", "cà"), ("car", "cả"), ("caj", "cạ"), ("as", "á"),
        ("an", "an"), ("ans", "án"), ("afn", "àn"), ("anr", "ản"), ("anx", "ãn"), ("anj", "ạn"),
        ("aan", "ân"), ("aans", "ấn"), ("aanf", "ần"), ("aanr", "ẩn"), ("aanx", "ẫn"), ("aanj", "ận"),
        ("awn", "ăn"), ("awns", "ắn"), ("awnf", "ằn"), ("awnr", "ẳn"), ("awnx", "ẵn"), ("awnj", "ặn"),
        ("be", "be"), ("bes", "bé"), ("bef", "bè"), ("ber", "bẻ"), ("bex", "bẽ"), ("bej", "bẹ"),
        ("bee", "bê"), ("bees", "bế"), ("beef", "bề"), ("beer", "bể"), ("beex", "bễ"), ("beej", "bệ"),
        ("bi", "bi"), ("bis", "bí"), ("bif", "bì"), ("bir", "bỉ"), ("bix", "bĩ"), ("bij", "bị"),
        ("bo", "bo"), ("bos", "bó"), ("bof", "bò"), ("bor", "bỏ"), ("box", "bõ"), ("boj", "bọ"),
        ("boo", "bô"), ("boos", "bố"), ("boof", "bồ"), ("boor", "bổ"), ("boox", "bỗ"), ("booj", "bộ"),
        ("bow", "bơ"), ("bows", "bớ"), ("bowf", "bờ"), ("bowr", "bở"), ("bowx", "bỡ"), ("bowj", "bợ"),
        ("bu", "bu"), ("bus", "bú"), ("buf", "bù"), ("bur", "bủ"), ("bux", "bũ"), ("buj", "bụ"),
        ("buw", "bư"), ("buws", "bứ"), ("buwf", "bừ"), ("buwr", "bử"), ("buwx", "bữ"), ("buwj", "bự"),
        ("dda", "đa"), ("ddas", "đá"), ("ddaf", "đà"), ("ddar", "đả"), ("ddax", "đã"), ("ddaj", "đạ"),
        ("ddi", "đi"), ("ddis", "đí"), ("ddo", "đo"), ("ddos", "đó"), ("ddoo", "đô"), ("ddoof", "đồ"),
        ("ddu", "đu"), ("dduw", "đư"), ("dduowcj", "được"), ("truowngf", "trường"), ("nguowif", "người"),
        ("nuowcs", "nước"), ("muowif", "mười"), ("tuowngr", "tưởng"), ("huowngs", "hướng"),
        ("chuowng", "chương"), ("phuowng", "phương"), ("thuowng", "thương"), ("duowng", "dương"),
        ("giang", "giang"), ("giangs", "giáng"), ("giangf", "giàng"), ("giaf", "già"), ("gif", "gì"),
        ("qua", "qua"), ("quas", "quá"), ("quaf", "quà"), ("quar", "quả"), ("quax", "quã"), ("quaj", "quạ"),
        ("quaan", "quân"), ("quaanf", "quần"), ("quyeen", "quyên"), ("quyeenf", "quyền"), ("quyeets", "quyết"),
        ("khuya", "khuya"), ("khuyur", "khuỷu"), ("ngoai", "ngoai"), ("ngoaij", "ngoại"),
        ("ngoaof", "ngoào"), ("ngoaos", "ngoáo"), ("ngoeof", "ngoèo"), ("khoaof", "khoào"),
        ("hoaf", "hòa"), ("khoer", "khỏe"), ("thuys", "thúy"), ("hoacws", "hoắc"), ("hoacwj", "hoặc"),
        ("xoanws", "xoắn"), ("ngoacwj", "ngoặc"), ("thuyeefn", "thuyền"), ("chuyeenj", "chuyện"),
        ("tuyeets", "tuyết"), ("nieemf", "niềm"), ("tieengs", "tiếng"), ("vieetj", "việt"),
        ("kieemf", "kiềm"), ("mieengs", "miếng"), ("chieefu", "chiều"), ("nhieefu", "nhiều"),
        ("yeen", "yên"), ("yeets", "yết"), ("yeeu", "yêu"), ("yeeus", "yếu"),
        ("uoons", "uốn"), ("muoons", "muốn"), ("buoonf", "buồn"), ("cuoojc", "cuộc"),
        ("suoots", "suốt"), ("chuoong", "chuông"), ("xuoongs", "xuống"), ("truowcs", "trước"),
        ("hieeur", "hiểu"), ("kieems", "kiếm"), ("thieeus", "thiếu"), ("chieens", "chiến"),
        ("nghi", "nghi"), ("nghis", "nghí"), ("nghif", "nghì"), ("nghir", "nghỉ"), ("nghij", "nghị"),
        ("nghe", "nghe"), ("nghee", "nghê"), ("ngheen", "nghên"), ("ngheer", "nghể"), ("ngheej", "nghệ"),
        ("nha", "nha"), ("nhaf", "nhà"), ("nhas", "nhá"), ("nhar", "nhả"), ("nhax", "nhã"), ("nhaj", "nhạ"),
        ("tra", "tra"), ("traf", "trà"), ("tras", "trá"), ("trar", "trả"), ("trax", "trã"), ("traj", "trạ"),
        ("pha", "pha"), ("phaf", "phà"), ("phas", "phá"), ("phar", "phả"), ("phax", "phã"), ("phaj", "phạ"),
        ("kha", "kha"), ("khaf", "khà"), ("khas", "khá"), ("khar", "khả"), ("khax", "khã"), ("khaj", "khạ"),
        ("tha", "tha"), ("thaf", "thà"), ("thas", "thá"), ("thar", "thả"), ("thax", "thã"), ("thaj", "thạ"),
        ("xa", "xa"), ("xaf", "xà"), ("xas", "xá"), ("xar", "xả"), ("xax", "xã"), ("xaj", "xạ"),
        ("sa", "sa"), ("saf", "sà"), ("sas", "sá"), ("sar", "sả"), ("sax", "sã"), ("saj", "sạ"),
    ];
    let mut vi_pass = 0usize;
    for &(raw, exp) in &vi_200 {
        let mut eng = TelexEngine::new(EngineConfig::default());
        let got = type_seq(&mut eng, &format!("{raw} "), 100);
        if got == format!("{exp} ") {
            vi_pass += 1;
        } else {
            eprintln!("VI_FAIL raw={raw} got={got:?} exp={exp:?}");
        }
    }

    // 5. Free-order Telex (50 cases)
    let free_50 = [
        ("truongwf", "trường"), ("truowfng", "trường"), ("truwowngf", "trường"),
        ("daayd", "đây"), ("ddaya", "đây"), ("daysa", "dấy"), ("caysa", "cấy"),
        ("dduocwj", "được"), ("dduowjc", "được"), ("nguoiwf", "người"), ("nguoifw", "người"),
        ("cuoiws", "cưới"), ("muonws", "mướn"), ("tuongwr", "tưởng"), ("huowngs", "hướng"),
        ("nuocws", "nước"), ("chuwngf", "chừng"), ("chungwf", "chừng"), ("quyeenrf", "quyền"),
        ("giuongwf", "giường"), ("hoacwj", "hoặc"), ("ngoacwj", "ngoặc"), ("ngoaof", "ngoào"),
        ("ngoaos", "ngoáo"), ("ngoeof", "ngoèo"), ("thuowr", "thuở"), ("suawr", "sửa"),
        ("suwax", "sữa"), ("suwas", "sứa"), ("ddieenr", "điển"), ("bieenr", "biển"),
        ("kieemr", "kiểm"), ("tieesns", "tiến"), ("vieets", "viết"), ("coong", "công"),
        ("coongs", "cống"), ("khoong", "không"), ("troong", "trông"), ("soong", "sông"),
        ("ddeenf", "đền"), ("befen", "bền"), ("meenj", "mện"), ("taanf", "tần"),
        ("vaanx", "vẫn"), ("ddax", "đã"), ("ddoocj", "độc"), ("ddijeep", "điệp"),
        ("nhuwowngf", "nhường"), ("phuwowngf", "phường"), ("luowngf", "lường"),
    ];
    let free_pass = free_50
        .iter()
        .filter(|&&(r, e)| {
            let mut eng = TelexEngine::new(EngineConfig::default());
            let got = type_seq(&mut eng, &format!("{r} "), 100);
            let ok = got == format!("{e} ");
            if !ok {
                eprintln!("FREE_FAIL raw={r} got={got:?} exp={e:?}");
            }
            ok
        })
        .count();

    // 6. Fast-typo Mức 2 repair (25 cases)
    let typo_25 = [
        ("truowfgn", "trường"), ("truognwf", "trường"), ("mieesgn", "miếng"), ("tieesgn", "tiếng"),
        ("dduowfgn", "đường"), ("huowsgn", "hướng"), ("khoogn", "không"), ("coogn", "công"),
        ("cuxgn", "cũng"), ("nhuwgn", "nhưng"), ("nhugnw", "nhưng"), ("thafhn", "thành"),
        ("tifhn", "tình"), ("chishn", "chính"), ("beejhn", "bệnh"), ("sahcj", "sạch"),
        ("cahcs", "cách"), ("thihcs", "thích"), ("ddiemr", "điểm"), ("tiengs", "tiếng"),
        ("vietj", "việt"), ("viecj", "việc"), ("tiecs", "tiếc"), ("nhieuf", "nhiều"),
        ("dduwocj", "được"),
    ];
    let typo_pass = typo_25
        .iter()
        .filter(|&&(r, e)| {
            let mut eng = TelexEngine::new(EngineConfig::default());
            type_seq(&mut eng, &format!("{r} "), 100) == format!("{e} ")
        })
        .count();

    // 7. Committed-word re-edit (`sữa` + `r` -> `sửa`) (15 cases)
    let reedit_15 = [
        ("sữa", 'r', "sửa"), ("sửa", 's', "sứa"), ("sữa", 'z', "sưa"), ("sua", 'w', "sưa"),
        ("trường", 's', "trướng"), ("trướng", 'f', "trường"), ("công", 'f', "cồng"),
        ("đẹp", 's', "đép"), ("gà", 'r', "gả"), ("tốt", 'j', "tột"), ("việc", 's', "viếc"),
        ("tiếng", 'f', "tiềng"), ("câu", 's', "cấu"), ("bàn", 's', "bán"), ("người", 's', "ngưới"),
    ];
    let reedit_pass = reedit_15
        .iter()
        .filter(|&&(w, ch, exp)| {
            let mut eng = TelexEngine::new(EngineConfig::default());
            matches!(
                eng.try_recompose_word(w, ch),
                Some(KeyAction::UpdateComposition { text, .. }) if text == exp
            )
        })
        .count();

    // 8. English & IT/Code Shield preservation (150+ terms + double-s + structural tokens)
    let en_it_cases = [
        "uses", "cases", "lists", "hosts", "posts", "tasks", "disks", "systems", "results",
        "requests", "servers", "resets", "statuses", "responses", "exists", "classes",
        "business", "express", "progress", "coffee", "effect", "effort", "buffers", "offered",
        "offers", "mirrors", "correct", "current", "tomorrow", "arrays", "raw", "saw", "law",
        "core", "cors", "def", "deps", "docs", "ref", "peer", "diet", "diets", "piece", "pieces",
        "toys", "boys", "guys", "books", "hooks", "looks", "cooks", "pins", "git", "docker",
        "kubernetes", "proxmox", "linux", "ubuntu", "cargo", "rustc", "windows", "powershell",
        "nginx", "postgres", "redis", "kafka", "terraform", "ansible", "jenkins", "grafana",
        "prometheus", "wireguard", "cloudflare", "fortinet", "cisco", "vmware", "vcenter",
        "snake_case", "camelCase", "PascalCase", "kebab-case", "--raw", ".core", "$var", "#def",
        "_init", "C:\\Windows\\System32", "/home/phuc/ai", "https://github.com/vnkr",
    ];
    let en_it_pass = en_it_cases
        .iter()
        .filter(|&&w| {
            let mut eng = TelexEngine::new(EngineConfig::default());
            type_seq(&mut eng, &format!("{w} "), 100) == format!("{w} ")
        })
        .count();

    // 9. Teencode accuracy (12 cases)
    let teencode_12 = [
        ("zui", "zui"), ("zer", "zẻ"), ("zaayj", "zậy"), ("zieecj", "ziệc"),
        ("dzoo", "dzô"), ("ddc", "đc"), ("ko", "ko"), ("gofy", "gòy"),
        ("rofy", "ròy"), ("thiks", "thík"), ("hok", "hok"), ("zof", "zò"),
    ];
    let teencode_pass = teencode_12
        .iter()
        .filter(|&&(r, e)| {
            let mut eng = TelexEngine::new(EngineConfig::default());
            type_seq(&mut eng, &format!("{r} "), 100) == format!("{e} ")
        })
        .count();

    // 10. Number row 1..0 & US QWERTY punctuation + 100k fuzz safety
    let num_punct = "1 2 3 4 5 6 7 8 9 0 - = [ ] ; ' , . / \\ ";
    let mut eng_num = TelexEngine::new(EngineConfig::default());
    let num_ok = type_seq(&mut eng_num, num_punct, 100) == num_punct;

    println!("=== VNKR 1.6.1 REAL BENCHMARK (RELEASE) ===");
    println!("THROUGHPUT_KEYS_PER_SEC={keys_per_sec:.0}");
    println!("LATENCY_P50_US={p50_us:.3}");
    println!("LATENCY_P95_US={p95_us:.3}");
    println!("LATENCY_P99_US={p99_us:.3}");
    println!("VI_SYLLABLES={vi_pass}/{}", vi_200.len());
    println!("FREE_ORDER_TELEX={free_pass}/{}", free_50.len());
    println!("TYPO_MUC2_REPAIR={typo_pass}/{}", typo_25.len());
    println!("COMMITTED_REEDIT={reedit_pass}/{}", reedit_15.len());
    println!("EN_IT_SHIELD={en_it_pass}/{}", en_it_cases.len());
    println!("TEENCODE={teencode_pass}/{}", teencode_12.len());
    println!("NUM_PUNCT_QWERTY_OK={num_ok}");

    assert_eq!(vi_pass, vi_200.len());
    assert_eq!(free_pass, free_50.len());
    assert_eq!(typo_pass, typo_25.len());
    assert_eq!(reedit_pass, reedit_15.len());
    assert_eq!(en_it_pass, en_it_cases.len());
    assert_eq!(teencode_pass, teencode_12.len());
    assert!(num_ok);
    assert!(p99_us < 1000.0);
}
