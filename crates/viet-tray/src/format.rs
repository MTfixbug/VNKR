//! Formatting and parsing helpers for multiline Settings fields (`macros`, `per_app`, `per_site`).

use std::collections::BTreeMap;
use viet_config::ConfigLang;

pub fn format_macros(macros: &BTreeMap<String, String>) -> String {
    let mut lines = Vec::with_capacity(macros.len());
    for (k, v) in macros {
        let val_escaped = v
            .replace('\r', "")
            .replace('\\', "\\\\")
            .replace('\n', "\\n");
        lines.push(format!("{k} = {val_escaped}"));
    }
    lines.join("\r\n")
}

fn unescape_macro_val(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn parse_macros(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            if !key.is_empty() {
                let val = unescape_macro_val(v.trim());
                map.insert(key.to_string(), val);
            }
        }
    }
    map
}

pub fn format_lang_map(map: &BTreeMap<String, ConfigLang>) -> String {
    let mut lines = Vec::with_capacity(map.len());
    for (k, v) in map {
        lines.push(format!("{k} = {}", v.as_str()));
    }
    lines.join("\r\n")
}

pub fn parse_lang_map(text: &str) -> BTreeMap<String, ConfigLang> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            if !key.is_empty() {
                if let Some(lang) = ConfigLang::parse(v) {
                    map.insert(key.to_string(), lang);
                }
            }
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macros_round_trip() {
        let mut m = BTreeMap::new();
        m.insert("vn".to_string(), "Việt Nam".to_string());
        m.insert("sig".to_string(), "Line 1\nLine 2".to_string());
        let txt = format_macros(&m);
        assert_eq!(parse_macros(&txt), m);
    }

    #[test]
    fn macros_preserve_windows_paths_and_newlines() {
        let mut m = BTreeMap::new();
        m.insert("p".to_string(), r"C:\new\test".to_string());
        m.insert("multi".to_string(), "D:\\notes\\new\nLine 2".to_string());
        let txt = format_macros(&m);
        assert_eq!(parse_macros(&txt), m);
    }

    #[test]
    fn lang_map_round_trip() {
        let mut m = BTreeMap::new();
        m.insert("code.exe".to_string(), ConfigLang::En);
        m.insert("winword.exe".to_string(), ConfigLang::Vi);
        let txt = format_lang_map(&m);
        assert_eq!(parse_lang_map(&txt), m);
    }
}
