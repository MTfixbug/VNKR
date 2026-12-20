//! Safe pure-Rust Windows `CF_HTML` text-node rewriter (`#![forbid(unsafe_code)]`).
//!
//! Guarantees:
//! - ONLY mutates text nodes inside `StartFragment..EndFragment`.
//! - NEVER touches HTML tags, attributes (`href`, `src`, `style`, `class`), or subtrees inside
//!   `<code>`, `<pre>`, `<kbd>`, `<script>`, `<style>`.
//! - Recomputes exact UTF-8 byte offsets `StartHTML`, `EndHTML`, `StartFragment`, `EndFragment`
//!   using fixed 10-digit zero-padded numbers so header length never shifts.
//! - If markup is malformed or too complex, returns `CfHtmlOutcome::FallbackToDiffPopup` instead
//!   of risking corrupted rich text.

use crate::proofread::{proofread_text, ProofreadOptions, WordChange};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CfHtmlOutcome {
    Rewritten {
        cf_html: Vec<u8>,
        changes: Vec<WordChange>,
    },
    Unchanged,
    FallbackToDiffPopup,
}

fn parse_header_offset(header: &str, key: &str) -> Option<usize> {
    for line in header.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix(key) {
            return val.trim().parse::<usize>().ok();
        }
    }
    None
}

fn decode_basic_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            if semi <= 10 {
                let ent = &after[..semi];
                let decoded = match ent {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some('\u{00A0}'),
                    _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                        u32::from_str_radix(&ent[2..], 16)
                            .ok()
                            .filter(|&code| code != 0 && (code >= 0x20 || matches!(code, 0x09 | 0x0A | 0x0D)))
                            .and_then(char::from_u32)
                    }
                    _ if ent.starts_with('#') => ent[1..]
                        .parse::<u32>()
                        .ok()
                        .filter(|&code| code != 0 && (code >= 0x20 || matches!(code, 0x09 | 0x0A | 0x0D)))
                        .and_then(char::from_u32),
                    _ => None,
                };
                if let Some(ch) = decoded {
                    out.push(ch);
                    rest = &after[semi + 1..];
                    continue;
                }
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn encode_html_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\u{00A0}' => out.push_str("&nbsp;"),
            c => out.push(c),
        }
    }
    out
}

fn tag_name(tag_inner: &str) -> (bool, &str) {
    let t = tag_inner.trim();
    let (is_close, rest) = match t.strip_prefix('/') {
        Some(r) => (true, r.trim_start()),
        None => (false, t),
    };
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '/')
        .unwrap_or(rest.len());
    (is_close, &rest[..end])
}

/// Safely proofread text nodes inside a Windows `CF_HTML` UTF-8 payload.
pub fn rewrite_cf_html(raw: &[u8], opts: &ProofreadOptions) -> CfHtmlOutcome {
    let Ok(full) = std::str::from_utf8(raw) else {
        return CfHtmlOutcome::FallbackToDiffPopup;
    };
    let Some(start_html) = parse_header_offset(full, "StartHTML:") else {
        return CfHtmlOutcome::FallbackToDiffPopup;
    };
    let Some(end_html) = parse_header_offset(full, "EndHTML:") else {
        return CfHtmlOutcome::FallbackToDiffPopup;
    };
    let Some(start_frag) = parse_header_offset(full, "StartFragment:") else {
        return CfHtmlOutcome::FallbackToDiffPopup;
    };
    let Some(end_frag) = parse_header_offset(full, "EndFragment:") else {
        return CfHtmlOutcome::FallbackToDiffPopup;
    };

    if !(start_html <= start_frag
        && start_frag <= end_frag
        && end_frag <= end_html
        && end_html <= full.len()
        && full.is_char_boundary(start_html)
        && full.is_char_boundary(start_frag)
        && full.is_char_boundary(end_frag)
        && full.is_char_boundary(end_html))
    {
        return CfHtmlOutcome::FallbackToDiffPopup;
    }

    let before_frag = &full[start_html..start_frag];
    let frag = &full[start_frag..end_frag];
    let after_frag = &full[end_frag..end_html];

    let mut new_frag = String::with_capacity(frag.len());
    let mut changes = Vec::new();
    let mut skip_depth: usize = 0; // inside <code>, <pre>, <kbd>, <script>, <style>
    let mut pos = 0usize;
    let bytes = frag.as_bytes();

    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            // HTML comment <!-- ... -->
            if frag[pos..].starts_with("<!--") {
                let Some(end_rel) = frag[pos + 4..].find("-->") else {
                    return CfHtmlOutcome::FallbackToDiffPopup;
                };
                let end = pos + 4 + end_rel + 3;
                new_frag.push_str(&frag[pos..end]);
                pos = end;
                continue;
            }
            // Find closing '>' respecting quotes
            let mut cursor = pos + 1;
            let mut quote: Option<u8> = None;
            let mut found_gt = None;
            while cursor < bytes.len() {
                let b = bytes[cursor];
                if let Some(q) = quote {
                    if b == q {
                        quote = None;
                    }
                } else if b == b'"' || b == b'\'' {
                    quote = Some(b);
                } else if b == b'>' {
                    found_gt = Some(cursor);
                    break;
                }
                cursor += 1;
            }
            let Some(gt) = found_gt else {
                return CfHtmlOutcome::FallbackToDiffPopup;
            };
            let tag_str = &frag[pos..=gt];
            let inner = &frag[pos + 1..gt];
            let self_closing = inner.trim_end().ends_with('/');
            if !self_closing && !inner.starts_with('!') && !inner.starts_with('?') {
                let (is_close, name) = tag_name(inner);
                if matches!(
                    name.to_ascii_lowercase().as_str(),
                    "code" | "pre" | "kbd" | "script" | "style"
                ) {
                    if is_close {
                        skip_depth = skip_depth.saturating_sub(1);
                    } else {
                        skip_depth = skip_depth.saturating_add(1);
                    }
                }
            }
            new_frag.push_str(tag_str);
            pos = gt + 1;
        } else {
            let next_lt = frag[pos..].find('<').map_or(frag.len(), |r| pos + r);
            let text_raw = &frag[pos..next_lt];
            if skip_depth == 0 && !text_raw.trim().is_empty() {
                let decoded = decode_basic_entities(text_raw);
                let res = proofread_text(&decoded, opts);
                if !res.changes.is_empty() {
                    changes.extend(res.changes);
                    new_frag.push_str(&encode_html_text(&res.output));
                } else {
                    new_frag.push_str(text_raw);
                }
            } else {
                new_frag.push_str(text_raw);
            }
            pos = next_lt;
        }
    }

    if changes.is_empty() {
        return CfHtmlOutcome::Unchanged;
    }

    // Preserve optional `SourceURL:...` line from original CF_HTML header.
    let source_url_line = full[..start_html]
        .lines()
        .find(|l| l.trim_start().starts_with("SourceURL:"))
        .map(|l| format!("{}\r\n", l.trim_end()))
        .unwrap_or_default();

    let body_len = before_frag.len() + new_frag.len() + after_frag.len();
    // Standard 10-digit zero-padded header (fixed byte length!).
    let header_dummy = format!(
        "Version:0.9\r\nStartHTML:{:010}\r\nEndHTML:{:010}\r\nStartFragment:{:010}\r\nEndFragment:{:010}\r\n{source_url_line}",
        0, 0, 0, 0
    );
    let h_len = header_dummy.len();
    let new_start_html = h_len;
    let new_start_frag = h_len + before_frag.len();
    let new_end_frag = new_start_frag + new_frag.len();
    let new_end_html = h_len + body_len;

    let mut out = String::with_capacity(new_end_html);
    out.push_str(&format!(
        "Version:0.9\r\nStartHTML:{new_start_html:010}\r\nEndHTML:{new_end_html:010}\r\nStartFragment:{new_start_frag:010}\r\nEndFragment:{new_end_frag:010}\r\n{source_url_line}"
    ));
    out.push_str(before_frag);
    out.push_str(&new_frag);
    out.push_str(after_frag);

    CfHtmlOutcome::Rewritten {
        cf_html: out.into_bytes(),
        changes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_cf_html(frag: &str) -> Vec<u8> {
        let prefix = "<html><body><!--StartFragment-->";
        let suffix = "<!--EndFragment--></body></html>";
        let dummy = "Version:0.9\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\nStartFragment:0000000000\r\nEndFragment:0000000000\r\n";
        let sh = dummy.len();
        let sf = sh + prefix.len();
        let ef = sf + frag.len();
        let eh = ef + suffix.len();
        format!(
            "Version:0.9\r\nStartHTML:{sh:010}\r\nEndHTML:{eh:010}\r\nStartFragment:{sf:010}\r\nEndFragment:{ef:010}\r\n{prefix}{frag}{suffix}"
        )
        .into_bytes()
    }

    #[test]
    fn rewrites_text_nodes_only_and_recomputes_utf8_offsets() {
        let raw = build_cf_html(
            "<p>Kiểm tra <a href=\"https://example.com/truongwf\">sữa lỗi</a> và <code>truongwf</code>!</p>",
        );
        let outcome = rewrite_cf_html(&raw, &ProofreadOptions::default());
        let CfHtmlOutcome::Rewritten { cf_html, changes } = outcome else {
            panic!("expected Rewritten, got {outcome:?}");
        };
        assert_eq!(changes.len(), 1);
        let s = std::str::from_utf8(&cf_html).expect("valid utf8");
        let sh = parse_header_offset(s, "StartHTML:").expect("sh");
        let eh = parse_header_offset(s, "EndHTML:").expect("eh");
        let sf = parse_header_offset(s, "StartFragment:").expect("sf");
        let ef = parse_header_offset(s, "EndFragment:").expect("ef");
        assert_eq!(eh, cf_html.len());
        let frag = &s[sf..ef];
        assert_eq!(
            frag,
            "<p>Kiểm tra <a href=\"https://example.com/truongwf\">sửa lỗi</a> và <code>truongwf</code>!</p>"
        );
        assert!(s[sh..eh].starts_with("<html><body>"));
        assert!(s[sh..eh].ends_with("</body></html>"));
    }

    #[test]
    fn malformed_html_falls_back_to_popup() {
        let raw = build_cf_html("<p>unclosed tag <a href=\"x");
        assert_eq!(
            rewrite_cf_html(&raw, &ProofreadOptions::default()),
            CfHtmlOutcome::FallbackToDiffPopup
        );
    }
}
