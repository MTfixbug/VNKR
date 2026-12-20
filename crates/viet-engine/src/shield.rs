//! IT/Code Shield and English vs Vietnamese auto-switch heuristics.

/// Characters that immediately identify a token as an IT/code/path/URL identifier when part of a word.
#[inline]
pub fn is_it_structural_char(ch: char) -> bool {
    matches!(
        ch,
        '_' | '/' | '\\' | ':' | '@' | '=' | '+' | '*' | '<' | '>' | '|' | '~' | '$' | '#' | '&'
    )
}

/// Detect structural IT/code patterns inside an active raw token:
/// - `_` (snake_case)
/// - digits (`v1.0.31`, `win11`, `x64`, `192.168.1.1`)
/// - path/URL/operator chars (`/`, `\`, `:`, `@`, `=`, ...)
/// - internal `.` or `-` (`obj.dir`, `kebab-case`, `config.toml`)
/// - internal uppercase (`camelCase`, `PascalCase`, `GitStatus`, `VBox`) while avoiding false-positive on ALL-CAPS like `TRƯỜNG` or `VIỆT`.
pub fn is_structural_it_token(raw: &str) -> bool {
    if raw.is_empty() {
        return false;
    }

    let mut has_lower = false;
    let mut saw_lower_then_upper = false;

    for ch in raw.chars() {
        if is_it_structural_char(ch) || ch.is_ascii_digit() || ch == '.' || ch == '-' {
            return true;
        }
        if ch.is_ascii_lowercase() {
            has_lower = true;
        } else if ch.is_ascii_uppercase() && has_lower {
            saw_lower_then_upper = true;
        }
    }

    // camelCase or PascalCase (an uppercase letter appears *after* a lowercase letter).
    // This deliberately allows fast-typed `DDuocwj` / `TRuongwf` (held Shift on initial letters).
    saw_lower_then_upper
}

const IT_KEYWORDS: &[&str] = &[
    "acl", "admin", "aes", "airflow", "ansible", "api", "argocd", "arp", "ascii", "async", "await",
    "awk", "azure", "backup", "bash", "bgp", "bios", "branch", "bridge", "browser", "btrfs",
    "build", "cargo", "cat", "cd", "ceph", "cert", "check", "chmod", "choco", "chown", "chrome",
    "cisco", "cli", "cloudflare", "cluster", "cmd", "code", "commit", "config", "const", "cp", "cpu",
    "crate", "csv", "curl", "debug", "deploy", "df", "dhcp", "diff", "diskpart", "dism", "dll",
    "dns", "docker", "docx", "domain", "drop", "du", "edge", "efi", "entra", "enum", "env", "esxi",
    "excel", "exe", "exfat", "ext4", "firefox", "firewall", "fn", "fortigate", "fortinet", "git",
    "github", "gitlab", "gmail", "gpo", "gpt", "gpu", "grafana", "grep", "gui", "haproxy", "hdd", "helm",
    "hex", "hmac", "http", "https", "iam", "icacls", "icmp", "ico", "idrac", "imap", "impl", "inf",
    "ipconfig", "ipmi", "ipsec", "iptables", "iscsi", "jenkins", "journalctl", "jpg", "json",
    "jwt", "kafka", "kms", "kubectl", "kvm", "ldap", "let", "linux", "localhost", "loki", "ls",
    "lvm", "lxc", "mail", "mbr", "merge", "mikrotik", "mount", "msi", "mtu", "mv", "mysql", "nas", "nat",
    "netsh", "network", "nfs", "nft", "nginx", "nmap", "node", "npm", "ntfs", "ntp", "nvim",
    "nvme", "oauth", "oidc", "openssl", "openvpn", "opnsense", "orm", "ospf", "outlook", "packer",
    "packet", "pdf", "pfsense", "ping", "pip", "png", "postgres", "powershell", "pptx",
    "prometheus", "prompt", "proxmox", "ps", "pub", "pull", "push", "pwd", "pwsh", "python", "qemu", "qos", "raid", "ram",
    "rdp", "rds", "redis", "reg", "regedit", "restore", "rm", "robocopy", "route", "router", "rsa",
    "rsync", "rustc", "rustup", "san", "scp", "script", "sdk", "sed", "server", "sfc", "slack",
    "smb", "smtp", "snmp", "software", "sql", "ssd", "ssh", "ssl", "status", "storage", "struct",
    "subnet", "sudo", "svg", "switch", "sys", "systemctl", "tcp", "tcpdump", "terraform", "tls",
    "tmux", "toml", "tracert", "traefik", "tsv", "ttl", "tui", "tunnel", "uac", "ubuntu", "udp",
    "uefi", "ufw", "vcenter", "vim", "vlan", "vmware", "vnc", "vpc", "vscode", "wget", "windows",
    "winget", "winrm", "wireguard", "wireshark", "wsl", "xfs", "xlsx", "xml", "yaml", "zfs", "zsh",
];

#[inline]
pub fn is_it_keyword(word_lower: &str) -> bool {
    IT_KEYWORDS.binary_search(&word_lower).is_ok()
}

/// Common English prose words (sorted) that are never switched/corrupted into Vietnamese.
const ENGLISH_WORDS: &[&str] = &[
    "abort", "about", "access", "actually", "address", "after", "alert", "align", "alpha", "also",
    "always", "amazing", "and", "another", "any", "anyone", "anything", "approve", "are", "array",
    "arrays", "assign", "audit", "available", "avg", "awesome", "back", "because", "before",
    "being", "believe", "benign", "best", "beta", "better", "between", "blame", "board", "body",
    "book", "books", "boss", "both", "boy", "boys", "bring", "buffer", "buffers", "bug", "bugs",
    "business", "but", "button", "calendar", "can", "cancel", "card", "case", "cases", "cell",
    "change", "changes", "channel", "chart", "chat", "cherry", "class", "classes", "clean",
    "clear", "click", "client", "clone", "close", "coffee", "col", "come", "comment", "community",
    "company", "complete", "component", "compress", "computer", "confirm", "continue", "cook",
    "cooks", "copy", "core", "correct", "cors", "cost", "could", "count", "country", "create",
    "cross", "current", "cursor", "customer", "dad", "dashboard", "data", "day", "dead", "decide",
    "decode", "decrypt", "deed", "deeds", "def", "default", "definitely", "delete", "deliver",
    "deps", "design", "dev", "developer", "device", "did", "died", "diet", "diets", "different",
    "discover", "disk", "disks", "docs", "dodo", "does", "done", "down", "download", "draft",
    "drag", "drive", "driver", "dud", "dude", "each", "edit", "effect", "effort", "eight",
    "element", "email", "enable", "encode", "encrypt", "end", "engine", "english", "error",
    "errors", "even", "evening", "every", "everybody", "everyone", "everything", "everywhere",
    "example", "exists", "exit", "experience", "export", "express", "extract", "fail", "failed",
    "failover", "false", "fast", "fatal", "favorite", "feature", "fetch", "field", "file", "files",
    "filter", "final", "find", "finish", "first", "five", "fix", "fixed", "flow", "flush", "focus",
    "folder", "follow", "for", "foreign", "forever", "fork", "form", "format", "fourth", "frame",
    "friend", "friends", "from", "full", "function", "game", "gate", "general", "generate", "get",
    "give", "good", "graph", "great", "group", "guy", "guys", "happy", "hash", "have", "header",
    "heap", "hello", "help", "here", "high", "hold", "hook", "hooks", "host", "hosts", "hotfix",
    "how", "however", "human", "icon", "impact", "import", "important", "index", "info", "init",
    "input", "install", "into", "issue", "issues", "john", "join", "junction", "just", "keep",
    "kernel", "key", "keys", "kill", "know", "language", "last", "later", "law", "learn", "leave",
    "less", "life", "like", "limit", "line", "link", "list", "lists", "live", "load", "local",
    "lock", "log", "logs", "long", "look", "looks", "loss", "love", "macro", "made", "main",
    "make", "makes", "many", "map", "master", "material", "maybe", "meeting", "memory", "menu",
    "method", "metric", "migrate", "min", "mirror", "mirrors", "miss", "mode", "model", "module",
    "money", "more", "morning", "most", "mouse", "move", "much", "music", "must", "mutex", "name",
    "national", "need", "never", "new", "next", "nice", "nightly", "nine", "nobody", "node",
    "none", "not", "note", "nothing", "now", "null", "off", "offer", "offered", "offers", "office",
    "often", "old", "one", "only", "open", "option", "order", "origin", "original", "other", "our",
    "out", "output", "over", "package", "page", "pair", "panel", "panic", "parse", "part",
    "partner", "pass", "paste", "patch", "path", "pause", "payload", "peer", "people", "perfect",
    "person", "personal", "phase", "phone", "photo", "piece", "pieces", "pin", "pins", "pipe",
    "plan", "play", "please", "pod", "pool", "port", "possible", "post", "posts", "press", "price",
    "print", "probably", "process", "product", "progress", "project", "protocol", "proxy", "pull",
    "push", "put", "quality", "query", "queue", "quick", "quit", "quota", "quote", "raw", "read",
    "ready", "real", "really", "rebase", "receive", "redo", "ref", "reference", "refresh", "reject",
    "release", "reload", "remember", "remote", "render", "reply", "report", "request", "requests",
    "reset", "resets", "resign", "response", "responses", "restart", "result", "results", "resume",
    "retry", "review", "rich", "right", "risk", "rollback", "root", "row", "rule", "rules", "run",
    "running", "rust", "same", "save", "saw", "say", "schedule", "scroll", "search", "second",
    "secret", "see", "send", "sense", "separate", "server", "servers", "service", "set", "setup",
    "seven", "several", "share", "sheet", "shell", "should", "show", "side", "sign", "simple",
    "since", "size", "sla", "sleep", "sli", "slice", "slide", "slo", "slow", "snapshot", "socket",
    "some", "someone", "something", "sorry", "sort", "spawn", "spec", "sprint", "squash", "stable",
    "stack", "staff", "stage", "start", "stash", "state", "statuses", "stay", "step", "still",
    "stop", "stream", "stress", "string", "study", "success", "such", "sum", "support", "sure",
    "symlink", "sync", "system", "systems", "table", "tag", "take", "task", "tasks", "team",
    "tech", "ten", "test", "tests", "text", "than", "thank", "thanks", "that", "the", "their",
    "them", "then", "there", "therefore", "these", "they", "thing", "think", "third", "this",
    "those", "thread", "ticket", "time", "timeout", "today", "together", "token", "tomorrow", "too",
    "tool", "tools", "top", "toy", "toys", "trace", "trait", "tray", "tree", "true", "try",
    "tuple", "turn", "type", "under", "understand", "undo", "update", "upgrade", "upload", "use",
    "used", "user", "users", "uses", "using", "value", "vault", "vendor", "verify", "version",
    "very", "video", "view", "volume", "wait", "want", "warn", "warning", "watch", "way", "web",
    "welcome", "well", "were", "what", "when", "where", "which", "while", "who", "why", "will",
    "win", "window", "with", "without", "word", "words", "work", "working", "world", "would",
    "write", "wrong", "year", "yes", "yesterday", "yet", "you", "your", "zero", "zone", "zoo",
    "zoom",
];

#[inline]
pub fn is_known_english_word(word_lower: &str) -> bool {
    ENGLISH_WORDS.binary_search(&word_lower).is_ok()
}

/// English words that collide with single-vowel Vietnamese Telex spellings (`was`, `six`, `sex`,
/// `tax`, `car`, `runs`, `gets`, `been`, `seen`, `low`, `char`, `rest`, `gif`, `sets`, ...).
/// Protected in `En` mode so they do not hijack `En -> Vi`, without breaking `Vi`-mode Vietnamese typing.
const EN_MODE_ONLY_WORDS: &[&str] = &[
    "add", "air", "ax", "bar", "bat", "bats", "beef", "been", "beer", "bits", "blood", "book",
    "boom", "boot", "box", "bus", "car", "cat", "cats", "char", "choose", "cookie", "cool",
    "cuts", "days", "deep", "dir", "door", "ear", "ex", "far", "feel", "feet", "flood", "floor",
    "food", "fool", "free", "gas", "gets", "gif", "good", "google", "green", "has", "her", "his",
    "hits", "hood", "hot", "hots", "jar", "keep", "lets", "look", "loop", "lot", "lots", "low",
    "maps", "max", "meet", "mix", "mood", "moon", "need", "nets", "noon", "nor", "odd", "our",
    "own", "ox", "per", "pool", "poor", "proof", "puts", "reboot", "rest", "roof", "room", "root",
    "runs", "school", "screen", "see", "seem", "seen", "sets", "sex", "shoot", "sir", "sits",
    "six", "sleep", "smooth", "soon", "speed", "spoon", "steel", "stood", "street", "sweet", "tar",
    "tax", "too", "tool", "tree", "var", "war", "was", "wax", "week", "wheel", "wood",
];

#[inline]
pub fn is_en_mode_protected_word(word_lower: &str) -> bool {
    if is_known_english_word(word_lower)
        || EN_MODE_ONLY_WORDS.binary_search(&word_lower).is_ok()
    {
        return true;
    }
    if let Some(stem) = word_lower.strip_suffix('s') {
        if stem.len() >= 2
            && (is_known_english_word(stem)
                || is_it_keyword(stem)
                || EN_MODE_ONLY_WORDS.binary_search(&stem).is_ok())
        {
            return true;
        }
    }
    false
}

/// Short ASCII words that are valid in both English and unaccented Vietnamese (`to`, `on`, `in`, ...).
/// Never trigger an EN<->VI mode switch on these words alone.
const AMBIGUOUS_SHORT_WORDS: &[&str] = &[
    "a", "an", "as", "at", "be", "by", "co", "da", "de", "do", "go", "ha", "he", "hi", "ho", "i",
    "if", "in", "is", "it", "la", "ma", "me", "my", "no", "of", "ok", "on", "or", "so", "ta", "te",
    "to", "up", "us", "va", "ve", "we",
];

#[inline]
pub fn is_ambiguous_short_word(word_lower: &str) -> bool {
    AMBIGUOUS_SHORT_WORDS.binary_search(&word_lower).is_ok()
}

const ENGLISH_CONTEXT_FUNCTION_WORDS: &[&str] = &[
    "a", "an", "as", "at", "be", "by", "do", "go", "he", "if", "in", "is", "it", "me", "my",
    "no", "of", "on", "or", "so", "to", "up", "us", "we",
];

#[inline]
pub fn is_english_context_function_word(word_lower: &str) -> bool {
    ENGLISH_CONTEXT_FUNCTION_WORDS
        .binary_search(&word_lower)
        .is_ok()
}

/// Strong English orthographic signals (real non-Vietnamese consonant clusters / suffixes).
/// Deliberately excludes standalone Telex keys (`f`, `j`, `w`, `z`) so Vietnamese typing errors are not misclassified.
pub fn has_english_cluster(word_lower: &str) -> bool {
    if word_lower.len() < 3 {
        return false;
    }
    if word_lower.len() >= 5 && word_lower.ends_with("ing") {
        return true;
    }
    const CLUSTERS: &[&str] = &[
        "str", "spr", "scr", "spl", "thr", "shr", "pr", "fr", "pl", "cl", "fl", "br", "dr", "gr",
        "cr", "sp", "st", "sk", "sw", "bl", "gl", "sl", "sh", "wh", "sm", "sn", "tw", "ck", "tion",
        "sion", "ment", "ness", "ght", "tch", "dge", "wr", "kn",
    ];
    CLUSTERS.iter().any(|pat| word_lower.contains(pat))
}

/// Detects consonants (`b`, `l`, `q`, `v`, and `k` outside teencode) appearing AFTER a vowel.
/// Zero valid Vietnamese syllables or fast-typing transpositions ever place those after a vowel.
pub fn has_post_vowel_non_vi_consonant(word_lower: &str, allow_teencode: bool) -> bool {
    let mut seen_vowel = false;
    for b in word_lower.bytes() {
        if matches!(b, b'a' | b'e' | b'i' | b'o' | b'u' | b'y') {
            seen_vowel = true;
        } else if seen_vowel && (matches!(b, b'b' | b'l' | b'q' | b'v') || (!allow_teencode && b == b'k')) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorted_tables_valid() {
        assert!(IT_KEYWORDS.windows(2).all(|w| w[0] < w[1]));
        assert!(ENGLISH_WORDS.windows(2).all(|w| w[0] < w[1]));
        assert!(EN_MODE_ONLY_WORDS.windows(2).all(|w| w[0] < w[1]));
        assert!(AMBIGUOUS_SHORT_WORDS.windows(2).all(|w| w[0] < w[1]));
        assert!(ENGLISH_CONTEXT_FUNCTION_WORDS.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn structural_it_tokens_detected() {
        for tok in [
            "snake_case",
            "camelCase",
            "PascalCase",
            "kebab-case",
            "obj.dir",
            "config.toml",
            "v1.0.31",
            "192.168.1.1",
            "C:\\Users\\Phuc",
            "/home/phuc/ai",
            "https://github.com/test",
            "user@host",
        ] {
            assert!(is_structural_it_token(tok), "expected IT token: {tok}");
        }
        for normal in ["truongwf", "Truongwf", "TRUONGWF", "more", "xin"] {
            assert!(!is_structural_it_token(normal), "unexpected IT token: {normal}");
        }
    }
}
