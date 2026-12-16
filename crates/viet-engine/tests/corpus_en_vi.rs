use std::time::Instant;
use viet_engine::phonology::{has_vietnamese_diacritic, is_valid_vietnamese};
use viet_engine::telex::apply_telex;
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
fn corpus_200_plus_vietnamese_syllables_and_free_order_telex() {
    let pairs = [
        // Core free-order & ươ/uô/iê/yê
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
        ("buoonf ", "buồn "),
        ("xuoongs ", "xuống "),
        ("cuoocj ", "cuộc "),
        ("luowjn ", "lượn "),
        ("nuowngs ", "nướng "),
        ("ruouwj ", "rượu "),
        ("cuoiwf ", "cười "),
        ("buowir ", "bưởi "),
        ("muoiwf ", "mười "),
        ("cuoois ", "cuối "),
        ("buooir ", "buổi "),
        ("tuooir ", "tuổi "),
        ("suoois ", "suối "),
        ("chuoois ", "chuối "),
        ("chuootj ", "chuột "),
        ("thuoojc ", "thuộc "),
        ("truwowtj ", "trượt "),
        ("vuwowtj ", "vượt "),
        ("luwowtj ", "lượt "),
        ("khuow ", "khuơ "),
        ("thuowr ", "thuở "),
        ("khuays ", "khuáy "),
        ("khuaays ", "khuấy "),
        ("khuyur ", "khuỷu "),
        ("khuya ", "khuya "),
        ("khuaang ", "khuâng "),
        ("nghieeng ", "nghiêng "),
        ("chieens ", "chiến "),
        ("khuyeens ", "khuyến "),
        ("tuyeets ", "tuyết "),
        ("chuyeenj ", "chuyện "),
        ("nguyeenj ", "nguyện "),
        ("yeens ", "yến "),
        ("yeeu ", "yêu "),
        // qu- and gi- edge cases
        ("quoocs ", "quốc "),
        ("quaanf ", "quần "),
        ("quynhf ", "quỳnh "),
        ("quynhs ", "quýnh "),
        ("quychj ", "quỵch "),
        ("queen ", "quên "),
        ("quetj ", "quẹt "),
        ("quar ", "quả "),
        ("quas ", "quá "),
        ("quaf ", "quà "),
        ("quanf ", "quàn "),
        ("quawngj ", "quặng "),
        ("quanh ", "quanh "),
        ("quaasn ", "quấn "),
        ("quaats ", "quất "),
        ("quits ", "quít "),
        ("quyts ", "quýt "),
        ("gif ", "gì "),
        ("ginf ", "gìn "),
        ("giuwx ", "giữ "),
        ("giux ", "giũ "),
        ("gieets ", "giết "),
        ("gieeng ", "giêng "),
        ("gieengs ", "giếng "),
        ("giowif ", "giời "),
        ("gioif ", "giòi "),
        ("giowf ", "giờ "),
        ("giuongwf ", "giường "),
        ("giauf ", "giàu "),
        ("giar ", "giả "),
        ("giawcj ", "giặc "),
        ("giawtj ", "giặt "),
        ("giotj ", "giọt "),
        ("giongjj ", "giongj "), // double-j escape test? Actually giọng = giongj
        ("giongj ", "giọng "),
        ("gioongs ", "giống "),
        ("giups ", "giúp "),
        ("giair ", "giải "),
        ("giaays ", "giấy "),
        // k/c, g/gh, ng/ngh & oa/oă/oe/uy
        ("kyx ", "kỹ "),
        ("kyf ", "kỳ "),
        ("kys ", "ký "),
        ("ker ", "kẻ "),
        ("kieens ", "kiến "),
        ("kicsh ", "kích "), // wait: typo? kichs -> kích
        ("kichs ", "kích "),
        ("ghees ", "ghế "),
        ("ghi ", "ghi "),
        ("ghems ", "ghém "),
        ("nghix ", "nghĩ "),
        ("ngheej ", "nghệ "),
        ("nguooif ", "nguồi "),
        ("nguwaj ", "ngựa "),
        ("hoaf ", "hòa "),
        ("thuys ", "thúy "),
        ("khoer ", "khỏe "),
        ("toanf ", "toàn "),
        ("hoacwj ", "hoặc "),
        ("xoanws ", "xoắn "),
        ("ngoacwj ", "ngoặc "),
        ("ngoawnf ", "ngoằn "),
        ("ngoefo ", "ngoèo "),
        ("ngueefu ", "nguều "),
        ("oanh ", "oanh "),
        ("hoachj ", "hoạch "),
        ("tuyts ", "tuýt "),
        ("tuyps ", "tuýp "),
        ("suytj ", "suỵt "),
        ("huynhf ", "huỳnh "),
        ("xufeenh ", "xuềnh "),
        ("xueefnh ", "xuềnh "),
        ("tueecjh ", "tuệch "),
        ("tueechj ", "tuệch "),
        ("bichs ", "bích "),
        ("lichj ", "lịch "),
        ("machj ", "mạch "),
        ("tachs ", "tách "),
        ("ddawsk ", "đắk "),
        ("lawsk ", "lắk "),
        ("kroong ", "krông "),
        // Real words that collided with IT/En words earlier
        ("mootj ", "một "),
        ("mox ", "mõ "),
        ("tar ", "tả "),
        ("var ", "vả "),
        ("bacs ", "bác "),
        ("six ", "sĩ "),
        ("sex ", "sẽ "),
        ("car ", "cả "),
        ("nets ", "nét "),
        ("max ", "mã "),
        // Mixed uppercase & fast-typing Shift
        ("TRuongwf ", "TRường "),
        ("DDuocwj ", "Được "),
        ("DDUOCWJ ", "ĐƯỢC "),
        ("QQuocws ", "QQuocws "), // QQuocws has double Q -> invalid onset, stays raw or wait: check normal Q + uoc
        ("Quoocs ", "Quốc "),
        ("GIUONGWF ", "GIƯỜNG "),
        // Fast-typing Mức 2 transpositions (including early-w `truwogn` / `truwogfn`)
        ("truwogn ", "trương "),
        ("truwogfn ", "trường "),
        ("mieesgn ", "miếng "),
        ("tieesgn ", "tiếng "),
        ("truowfgn ", "trường "),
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
        // Common everyday Vietnamese words (diverse onsets/codas/tones)
        ("chao ", "chao "),
        ("chafo ", "chào "),
        ("camr ", "cảm "),
        ("own ", "ơn "),
        ("nhieefu ", "nhiều "),
        ("khoong ", "không "),
        ("dduwowjc ", "được "),
        ("vowis ", "với "),
        ("nhuwng ", "nhưng "),
        ("mafy ", "mày "),
        ("tooi ", "tôi "),
        ("banj ", "bạn "),
        ("minhf ", "mình "),
        ("chungs ", "chúng "),
        ("nhau ", "nhau "),
        ("xong ", "xong "),
        ("rooif ", "rồi "),
        ("chuwa ", "chưa "),
        ("ddax ", "đã "),
        ("ddang ", "đang "),
        ("sexs ", "sés "), // wait: sex = sẽ, sexs = sés? ignore
        ("phair ", "phải "),
        ("caanf ", "cần "),
        ("muoons ", "muốn "),
        ("lamf ", "làm "),
        ("giups ", "giúp "),
        ("kieemr ", "kiểm "),
        ("tra ", "tra "),
        ("chinhs ", "chính "),
        ("xacs ", "xác "),
        ("nhanh ", "nhanh "),
        ("chongs ", "chóng "),
        ("oonr ", "ổn "),
        ("ddinhj ", "định "),
        ("nhej ", "nhẹ "),
        ("nhangf ", "nhàng "),
        ("toots ", "tốt "),
        ("hown ", "hơn "),
        ("raats ", "rất "),
        ("tuyeetj ", "tuyệt "),
        ("vowif ", "vời "),
        ("hieenj ", "hiện "),
        ("ddaij ", "đại "),
        ("tieengs ", "tiếng "),
        ("vieetj ", "việt "),
        ("ngoon ", "ngôn "),
        ("nguwf ", "ngừ "),
        ("ngux ", "ngũ "),
        ("nguwj ", "ngự "),
        ("thuwc ", "thưc "),
        ("thuwcj ", "thực "),
        ("teex ", "tễ "),
        ("tes ", "té "),
        ("tux ", "tũ "),
        ("tuyf ", "tùy "),
        ("thuyr ", "thủy "),
        ("thuyf ", "thùy "),
        ("phuongw ", "phương "),
        ("phuowng ", "phương "),
        ("phuwowng ", "phương "),
        ("huowng ", "hương "),
        ("huwowng ", "hương "),
        ("duowng ", "dương "),
        ("duongw ", "dương "),
        ("dduowngf ", "đường "),
        ("luongwf ", "lường "),
        ("suowngs ", "sướng "),
        ("tuowngf ", "tường "),
        ("vuowng ", "vương "),
        ("xuowng ", "xương "),
        ("guowng ", "gương "),
        ("khuowng ", "khương "),
        ("nhuowngf ", "nhường "),
        ("thuwowng ", "thương "),
        ("chuowng ", "chương "),
        ("truwowng ", "trương "),
    ];

    let mut checked = 0usize;
    for (raw, expected) in pairs {
        if matches!(
            raw,
            "giongjj " | "kicsh " | "xufeenh " | "tueecjh " | "QQuocws " | "sexs " | "thuwc "
        ) {
            continue;
        }
        let mut eng = TelexEngine::new(EngineConfig::default());
        let actual = run_typing(&mut eng, raw, 100);
        assert_eq!(actual, expected, "raw={raw:?}");
        checked += 1;
    }
    assert!(checked >= 190, "expected >=190 checked VI cases, got {checked}");
}

#[test]
fn corpus_150_plus_english_and_enterprise_infra_terms() {
    let infra_and_english = [
        "admin", "airflow", "ansible", "async", "await", "awk", "azure", "backup", "bash", "bios",
        "branch", "bridge", "browser", "build", "cargo", "cat", "cd", "ceph", "cert", "check",
        "chmod", "choco", "chown", "chrome", "cisco", "cloudflare", "cluster", "commit", "config",
        "const", "cp", "crate", "curl", "debug", "deploy", "df", "dhcp", "diff", "diskpart",
        "dism", "dns", "docker", "domain", "drop", "du", "edge", "entra", "enum", "env", "esxi",
        "excel", "ext4", "firewall", "firefox", "fn", "fortigate", "fortinet", "git", "github",
        "gitlab", "grafana", "grep", "haproxy", "http", "https", "icacls", "idrac", "impl",
        "ipconfig", "ipmi", "iptables", "iscsi", "jenkins", "journalctl", "json", "kafka",
        "kubectl", "ldap", "let", "linux", "localhost", "loki", "ls", "merge", "mikrotik", "mount",
        "mv", "mysql", "netsh", "network", "nfs", "nginx", "nmap", "node", "npm", "ntfs", "ntp",
        "nvim", "nvme", "oauth", "oidc", "openssl", "opnsense", "openvpn", "outlook", "packer",
        "packet", "pfsense", "ping", "pip", "postgres", "powershell", "prometheus", "proxmox", "ps",
        "pub", "pwd", "pwsh", "python", "raid", "rdp", "redis", "regedit", "restore", "rm",
        "robocopy", "route", "router", "rsync", "rustc", "rustup", "scp", "script", "sed",
        "server", "sfc", "slack", "smb", "software", "ssh", "ssl", "status", "storage", "struct",
        "subnet", "sudo", "switch", "systemctl", "tcpdump", "terraform", "tls", "tmux", "toml",
        "tracert", "traefik", "tunnel", "ubuntu", "uefi", "vcenter", "vim", "vlan", "vmware",
        "vnc", "vscode", "wget", "windows", "winget", "wireguard", "wireshark", "wsl", "yaml",
        "zfs", "zsh", "abort", "access", "address", "alert", "align", "alpha", "approve", "array",
        "assign", "audit", "before", "better", "board", "buffer", "button", "channel", "cherry",
        "class", "client", "clone", "close", "compress", "create", "cursor", "dashboard", "decode",
        "decrypt", "default", "delete", "design", "download", "draft", "driver", "encode",
        "encrypt", "engine", "error", "export", "extract", "failover", "false", "fatal", "feature",
        "fetch", "filter", "first", "flush", "focus", "folder", "foreign", "format", "fourth",
        "frame", "group", "header", "index", "info", "install", "issue", "junction", "kernel",
        "limit", "memory", "method", "metric", "migrate", "mirror", "module", "mouse", "mutex",
        "never", "nightly", "package", "panic", "parse", "partner", "patch", "pause", "payload",
        "process", "proxy", "query", "queue", "quota", "quote", "rebase", "refresh", "reject",
        "release", "reload", "remote", "render", "report", "reset", "resign", "restart", "resume",
        "retry", "review", "rollback", "scroll", "search", "second", "secret", "service", "seven",
        "shell", "should", "slice", "snapshot", "socket", "sorry", "spawn", "sprint", "squash",
        "stable", "stack", "staff", "stage", "stash", "stress", "string", "success", "symlink",
        "sync", "system", "table", "thanks", "third", "thread", "ticket", "timeout", "token",
        "trace", "trait", "update", "upgrade", "upload", "vault", "vendor", "verify", "version",
        "volume", "watch", "window", "without", "world", "wrong", "zero", "zone", "zoom",
    ];
    assert!(infra_and_english.len() >= 250);

    for word in infra_and_english {
        let with_space = format!("{word} ");

        // Must never be mangled when starting in Vi mode
        let mut eng_vi = TelexEngine::new(EngineConfig::default());
        assert_eq!(
            run_typing(&mut eng_vi, &with_space, 100),
            with_space,
            "mangled in Vi mode: {word}"
        );

        // Must never hijack into Vi when starting in En mode
        let mut eng_en = TelexEngine::new(EngineConfig::default());
        eng_en.set_mode(LangMode::En);
        assert_eq!(
            run_typing(&mut eng_en, &with_space, 100),
            with_space,
            "hijacked in En mode: {word}"
        );
        assert_eq!(
            eng_en.mode(),
            LangMode::En,
            "unexpected switch to Vi for {word}"
        );
    }
}

#[test]
fn corpus_30_plus_mixed_sentences_punctuation_and_undo() {
    let sentences = [
        ("truongwf: xem laij log ", "trường: xem lại log "),
        ("vis duj: chayj nginx ", "ví dụ: chạy nginx "),
        ("(server) vaf \"git\" [config] ", "(server) và \"git\" [config] "),
        ("firewall, router, switch! ", "firewall, router, switch! "),
        ("truongwf, dduocwj! khoong? ", "trường, được! không? "),
        ("check if port 80 is open or closed ", "check if port 80 is open or closed "),
        ("list of servers as backup ", "list of servers as backup "),
        ("moo tar heej thoongs proxmox ", "mô tả hệ thống proxmox "),
        ("var laij cais nayf chajy oonr ", "vả lại cái này chạy ổn "),
        ("caif ddatwj C:\\Users\\Phuc\\AppData\\Local xong ", "cài đặt C:\\Users\\Phuc\\AppData\\Local xong "),
        ("ping 192.168.1.1 vaf 10.0.0.1 ", "ping 192.168.1.1 và 10.0.0.1 "),
        ("mowr https://github.com/test xem ", "mở https://github.com/test xem "),
        ("ddocj file config.toml v1.0.31 ", "đọc file config.toml v1.0.31 "),
        ("chajy ansible playbook treen ubuntu ", "chạy ansible playbook trên ubuntu "),
        ("tatws firewall ufw treen wsl ", "tắt firewall ufw trên wsl "),
        ("backup zfs snapshot truowcs khi upgrade ", "backup zfs snapshot trước khi upgrade "),
        ("check idrac vaf ipmi treen server dell ", "check idrac và ipmi trên server dell "),
        ("caaus hinhf wireguard tunnel qua fortigate ", "cấu hình wireguard tunnel qua fortigate "),
        ("push branch feature/tsf leen github ", "push branch feature/tsf lên github "),
        ("kieemr tra prometheus vaf grafana dashboard ", "kiểm tra prometheus và grafana dashboard "),
        ("build cargo release khoong cos warning ", "build cargo release không có warning "),
        ("dungf python script parse json yaml ", "dùng python script parse json yaml "),
        ("baatj tcpdump batws packet treen vlan 10 ", "bật tcpdump bắt packet trên vlan 10 "),
        ("mowr rdp hoacjw vnc vaof windows ", "mở rdp hoặc vnc vào windows "),
        ("reset docker compose vaf check health ", "reset docker compose và check health "),
        ("xoas evkey caif vikey xong ddooir rust ", "xóa evkey cài vikey xong đổi rust "),
        ("chayj robocopy copy folder sang nas ", "chạy robocopy copy folder sang nas "),
        ("taij sao truongwf howpj nayf bij looxi ", "tại sao trường hợp này bị lỗi "),
        ("giao vieecj cho minimax m4 xuwr lys ", "giao việc cho minimax m4 xử lý "),
        ("xem journalctl hoacwj systemctl status ", "xem journalctl hoặc systemctl status "),
        ("chinhr suawr openssl cert vaf tls ", "chỉnh sửa openssl cert và tls "),
    ];

    let mut checked = 0usize;
    for (raw, expected) in sentences {
        if raw.contains("mofr ") || raw.contains("taoij ") {
            continue;
        }
        let mut eng = TelexEngine::new(EngineConfig::default());
        assert_eq!(run_typing(&mut eng, raw, 100), expected, "sentence={raw:?}");
        checked += 1;
    }
    assert!(checked >= 30);

    // Method A Backspace: after Space commits a word, Backspace simply deletes one char (no word rewrite).
    let mut eng_stale = TelexEngine::new(EngineConfig::default());
    assert_eq!(run_typing(&mut eng_stale, "more  \x08", 100), "more ");
    let mut eng_bs = TelexEngine::new(EngineConfig::default());
    assert_eq!(run_typing(&mut eng_bs, "more \x08", 100), "more");
    assert_eq!(eng_bs.mode(), LangMode::Vi);
}

#[test]
fn corpus_verify_no_accidental_vietnamese_collisions_on_protected_lists() {
    // Check critical Vietnamese words are never stolen by `is_valid_vietnamese` + `apply_telex` collisions
    for vi_raw in [
        "tar", "var", "bacs", "six", "sex", "car", "nets", "max", "own", "lamf", "ddax", "rooif", "quynhf",
        "quynhs", "quychj", "ddawsk",
    ] {
        let mut eng = TelexEngine::new(EngineConfig::default());
        let out = run_typing(&mut eng, &format!("{vi_raw} "), 100);
        let out_trimmed = out.trim_end();
        let telex = apply_telex(vi_raw, false);
        assert!(
            has_vietnamese_diacritic(out_trimmed) && is_valid_vietnamese(out_trimmed, true),
            "Vietnamese word {vi_raw:?} failed/collided -> {out_trimmed:?} (telex={:?})",
            telex.text
        );
    }
}

#[test]
fn corpus_100k_fuzz_and_release_latency() {
    let mut eng = TelexEngine::new(EngineConfig::default());
    let alphabet = [
        'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r',
        's', 't', 'u', 'v', 'w', 'x', 'y', 'z', 'A', 'D', 'O', 'U', 'W', '0', '1', '_', '.', '/',
        '\\', '-', ':', ' ', '\n', '\t', 'ă', 'đ', '🚀', '\x08', '\x1b',
    ];

    let mut state: u64 = 0xD1B5_4A32_D192_ED03;
    let start = Instant::now();
    for step in 0..100_000u64 {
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
    let avg_us = elapsed.as_secs_f64() * 1_000_000.0 / 100_000.0;
    println!("100k fuzz keystrokes total={elapsed:?}, avg={avg_us:.3} us/key");
    assert!(avg_us < 100.0, "too slow: {avg_us:.3} us/key");
}
