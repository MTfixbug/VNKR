//! Selection Proofread & Retroactive Fix engine (Mốc 3.3 & 3.4).
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`):
//! 1. Immutable Span Masking Tokenizer freezes code blocks, inline code, URLs, emails,
//!    Windows/Linux paths, CLI flags, env vars, hardware part numbers (`R760xs`, `ME5024`,
//!    `XGS3100`), versions (`v1.9.0`), IPs/CIDRs, currency, dates, acronyms (`NAS`, `VLAN`,
//!    `RAID`, `SLA`, `VAT`), and preserves exact line endings (`\r\n` vs `\n`), indentation,
//!    and list markers (`- `, `* `, `1. `).
//! 2. Repairs fast QWERTY slips, accidental English-mode Telex words (`truongwf` -> `trường`),
//!    and 2-word Vietnamese contextual pairs while honoring Safety Invariants 1 & 2 and
//!    `learned_whitelist`.

use std::collections::BTreeSet;

use crate::fst_dict::is_fst_english_word;
use crate::phonology::{has_vietnamese_diacritic, is_valid_vietnamese};
use crate::predict::{
    is_protected_chat_abbrev, predict_vi_context_pair, predict_vi_nonword_typo,
    VI_TWO_WORD_CONTEXT_FIXES,
};
use crate::shield::{is_it_keyword, is_known_english_word};
use crate::telex::{apply_telex_with_options, InputMethod, TelexOptions};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProofSpan<'a> {
    Immutable(&'a str),
    Mutable(&'a str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordChange {
    pub original: String,
    pub corrected: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofreadOptions {
    pub modern_orthography: bool,
    pub teencode: bool,
    pub learned_whitelist: BTreeSet<String>,
}

impl Default for ProofreadOptions {
    fn default() -> Self {
        Self {
            modern_orthography: false,
            teencode: true,
            learned_whitelist: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofreadResult {
    pub output: String,
    pub changes: Vec<WordChange>,
}

/// Tokenize text into immutable (protected) and mutable spans while preserving EVERY byte of
/// whitespace, `\r\n` vs `\n`, indentation, list markers, code, URLs, paths, numbers, and acronyms.
pub fn tokenize_preserving_layout(input: &str) -> Vec<ProofSpan<'_>> {
    let mut spans = Vec::new();
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;
    let mut mutable_start: Option<usize> = None;

    fn flush_mutable<'a>(
        input: &'a str,
        spans: &mut Vec<ProofSpan<'a>>,
        m_start: &mut Option<usize>,
        end: usize,
    ) {
        if let Some(s) = m_start.take() {
            if s < end {
                spans.push(ProofSpan::Mutable(&input[s..end]));
            }
        }
    }

    while pos < len {
        // 1. Fenced code block ```...```
        if input[pos..].starts_with("```") {
            flush_mutable(input, &mut spans, &mut mutable_start, pos);
            let close = input[pos + 3..]
                .find("```")
                .map_or(len, |off| pos + 3 + off + 3);
            spans.push(ProofSpan::Immutable(&input[pos..close]));
            pos = close;
            continue;
        }

        // 2. Inline code `...` (does not span across newline)
        if bytes[pos] == b'`' {
            flush_mutable(input, &mut spans, &mut mutable_start, pos);
            let rest = &input[pos + 1..];
            let end = match rest.find(['`', '\n', '\r']) {
                Some(off) if rest.as_bytes()[off] == b'`' => pos + 1 + off + 1,
                Some(off) => pos + 1 + off,
                None => len,
            };
            spans.push(ProofSpan::Immutable(&input[pos..end]));
            pos = end;
            continue;
        }

        // 3. Preserve exact line endings `\r\n` / `\n`
        if bytes[pos] == b'\r' && pos + 1 < len && bytes[pos + 1] == b'\n' {
            flush_mutable(input, &mut spans, &mut mutable_start, pos);
            spans.push(ProofSpan::Immutable(&input[pos..pos + 2]));
            pos += 2;
            continue;
        }
        if bytes[pos] == b'\n' || bytes[pos] == b'\r' {
            flush_mutable(input, &mut spans, &mut mutable_start, pos);
            spans.push(ProofSpan::Immutable(&input[pos..pos + 1]));
            pos += 1;
            continue;
        }

        // 4. Preserve whitespace verbatim
        let ch = input[pos..].chars().next().unwrap_or(' ');
        if ch.is_whitespace() {
            flush_mutable(input, &mut spans, &mut mutable_start, pos);
            let next = pos + ch.len_utf8();
            spans.push(ProofSpan::Immutable(&input[pos..next]));
            pos = next;
            continue;
        }

        // 5. Read one non-whitespace chunk and inspect whether it is an immutable technical token.
        let chunk_start = pos;
        let mut chunk_end = pos;
        while chunk_end < len {
            let c = input[chunk_end..].chars().next().unwrap_or(' ');
            if c.is_whitespace() || c == '`' {
                break;
            }
            chunk_end += c.len_utf8();
        }
        let chunk = &input[chunk_start..chunk_end];

        // Peel trailing sentence punctuation cleanly so e.g. `mail.` keeps `mail` distinct from `.`
        // while keeping internal punctuation intact (`192.168.1.1`, `v1.9.0`, `C:\Users\dev`, `https://a.com/x`).
        if is_immutable_chunk(chunk) || is_immutable_with_trailing_punct(chunk) {
            flush_mutable(input, &mut spans, &mut mutable_start, chunk_start);
            spans.push(ProofSpan::Immutable(chunk));
        } else if mutable_start.is_none() {
            mutable_start = Some(chunk_start);
        }
        pos = chunk_end;
    }

    flush_mutable(input, &mut spans, &mut mutable_start, len);
    spans
}

fn strip_outer_punct(chunk: &str) -> &str {
    chunk.trim_matches(|c: char| {
        matches!(
            c,
            ',' | '.' | ';' | ':' | '!' | '?' | ')' | '(' | '[' | ']' | '{' | '}' | '"' | '\''
        )
    })
}

fn is_immutable_with_trailing_punct(chunk: &str) -> bool {
    let core = strip_outer_punct(chunk);
    !core.is_empty() && core.len() != chunk.len() && is_immutable_chunk(core)
}

fn is_immutable_chunk(tok: &str) -> bool {
    if tok.is_empty() {
        return false;
    }
    // Bullet / list markers
    if matches!(tok, "-" | "*" | "+" | "•") {
        return true;
    }
    // URLs
    let lower = tok.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("ftp://")
        || lower.starts_with("ssh://")
        || lower.starts_with("www.")
    {
        return true;
    }
    // CLI flags, env vars, mentions, hashtags, dotfiles, Windows/POSIX paths
    if tok.starts_with("--")
        || (tok.starts_with('-') && tok.len() >= 2 && tok.as_bytes()[1].is_ascii_alphanumeric())
        || tok.starts_with('$')
        || tok.starts_with('@')
        || tok.starts_with('#')
        || tok.starts_with('/')
        || tok.starts_with('\\')
        || tok.starts_with("~/")
        || tok.starts_with("./")
        || tok.starts_with(".\\")
        || (tok.starts_with('%') && tok.ends_with('%') && tok.len() >= 3)
        || (tok.starts_with('.') && tok.len() >= 2 && tok.as_bytes()[1].is_ascii_alphabetic())
    {
        return true;
    }
    // Email address
    if tok.contains('@') && tok.contains('.') {
        return true;
    }
    // Windows drive path or UNC path (`C:\...`, `D:/...`)
    if tok.len() >= 3
        && tok.as_bytes()[0].is_ascii_alphabetic()
        && tok.as_bytes()[1] == b':'
        && matches!(tok.as_bytes()[2], b'\\' | b'/')
    {
        return true;
    }
    // Contains any digit (`R760xs`, `ME5024`, `XGS3100`, `v1.9.0`, `192.168.1.0/24`, `100.000đ`, `$50`, `20/12/2026`)
    if tok.bytes().any(|b| b.is_ascii_digit()) {
        return true;
    }
    // Contains code/path/domain structural symbols (allow trailing sentence colon like `Lưu ý:`)
    if tok.contains('_')
        || tok.contains('\\')
        || tok.contains('/')
        || tok.contains('=')
        || tok.trim_end_matches(':').contains(':')
    {
        return true;
    }
    // Domain-like tokens (`example.com`, `vnkr.vn`, `docs.io`)
    if tok.contains('.') && !tok.ends_with('.') && !tok.starts_with('.') {
        if let Some(tld) = tok.rsplit('.').next() {
            if tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic()) {
                return true;
            }
        }
    }
    // camelCase / PascalCase identifiers (`getConfig`, `VietRustIME`)
    let mut seen_lower = false;
    for ch in tok.chars() {
        if ch.is_ascii_lowercase() {
            seen_lower = true;
        } else if ch.is_ascii_uppercase() && seen_lower {
            return true;
        }
    }
    // ALL-CAPS acronyms (`NAS`, `VLAN`, `RAID`, `SLA`, `VAT`, `API`, ...) — keep frozen!
    let alpha_chars: Vec<char> = tok.chars().filter(|c| c.is_alphabetic()).collect();
    alpha_chars.len() >= 2 && alpha_chars.iter().all(|c| c.is_ascii_uppercase())
}

/// Attempt to reconstruct a Vietnamese word accidentally typed in English mode using Telex keys
/// (e.g. `truongwf` -> `trường`, `tieengs` -> `tiếng`, `viecj` -> `việc`, `ddiemr` -> `điểm`).
fn try_reconstruct_raw_telex(word: &str, opts: &ProofreadOptions) -> Option<String> {
    if word.len() < 3 || !word.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    let lower = word.to_ascii_lowercase();
    if opts.learned_whitelist.contains(&lower)
        || is_known_english_word(&lower)
        || is_it_keyword(&lower)
        || is_fst_english_word(&lower)
        || is_protected_chat_abbrev(&lower)
    {
        return None;
    }

    // Must contain an unambiguous Telex marker (`w`, `z`, `f`, `j`, `dd`, `aa`, `ee`, `oo`) or
    // end in a Vietnamese tone key (`s`, `r`, `x`) that produces a valid accented Vietnamese syllable.
    let has_telex_sig = lower.contains('w')
        || lower.contains('z')
        || lower.contains('f')
        || lower.contains('j')
        || lower.contains("dd")
        || lower.contains("aa")
        || lower.contains("ee")
        || lower.contains("oo")
        || lower.ends_with(['s', 'r', 'x']);
    if !has_telex_sig {
        return None;
    }

    let telex_opts = TelexOptions {
        modern_orthography: opts.modern_orthography,
        w_to_u_horn: false,
        input_method: InputMethod::Telex,
    };
    let out = apply_telex_with_options(word, telex_opts);
    if out.transformed
        && has_vietnamese_diacritic(&out.text)
        && is_valid_vietnamese(&out.text, opts.teencode)
        && out.text != word
    {
        return Some(out.text);
    }

    // Also try Mức 2 transposition/missing-circumflex repair (`viecj` -> `việc`, `ddiemr` -> `điểm`, `truowfgn` -> `trường`).
    crate::typo::repair_fast_typo_with_method(
        word,
        &out.text,
        opts.modern_orthography,
        opts.teencode,
        InputMethod::Telex,
    )
}

fn split_word_punct(raw: &str) -> (&str, &str, &str) {
    let start = raw
        .char_indices()
        .find(|&(_, c)| c.is_alphabetic())
        .map_or(raw.len(), |(i, _)| i);
    let end = raw
        .char_indices()
        .rev()
        .find(|&(_, c)| c.is_alphabetic())
        .map_or(start, |(i, c)| i + c.len_utf8());
    (&raw[..start], &raw[start..end], &raw[end..])
}

/// Proofread plain text while strictly preserving layout, line endings, code, paths, numbers, and acronyms.
pub fn proofread_text(input: &str, opts: &ProofreadOptions) -> ProofreadResult {
    let spans = tokenize_preserving_layout(input);
    let mut output = String::with_capacity(input.len());
    let mut changes: Vec<WordChange> = Vec::new();

    // Track mutable word slots across spans separated only by single ASCII space (`" "`)
    // so 2-word contextual repairs (`so sáng` -> `so sánh`, `đặt biết` -> `đặc biệt`, `bửa nay` -> `bữa nay`) work cleanly!
    struct PendingWord {
        prefix: String,
        word: String,
        suffix: String,
    }
    let mut words_in_run: Vec<PendingWord> = Vec::new();
    let mut sep_between: Vec<String> = Vec::new(); // len = words_in_run.len().saturating_sub(1)

    let flush_run = |run: &mut Vec<PendingWord>,
                     seps: &mut Vec<String>,
                     out: &mut String,
                     changes: &mut Vec<WordChange>| {
        if run.is_empty() {
            return;
        }
        // Pass 1: single-word fixes (non-word QWERTY typos + raw English-mode Telex recovery).
        let mut modified_in_pass1 = vec![false; run.len()];
        for (idx, slot) in run.iter_mut().enumerate() {
            let lower_ascii = slot.word.to_ascii_lowercase();
            if opts.learned_whitelist.contains(&lower_ascii)
                || is_known_english_word(&lower_ascii)
                || is_it_keyword(&lower_ascii)
                || is_fst_english_word(&lower_ascii)
                || is_protected_chat_abbrev(&slot.word.to_lowercase())
            {
                continue;
            }
            if let Some(fixed) = predict_vi_nonword_typo(&slot.word, opts.modern_orthography) {
                if fixed != slot.word {
                    changes.push(WordChange {
                        original: slot.word.clone(),
                        corrected: fixed.clone(),
                    });
                    slot.word = fixed;
                    modified_in_pass1[idx] = true;
                    continue;
                }
            }
            if !has_vietnamese_diacritic(&slot.word) {
                if let Some(fixed) = try_reconstruct_raw_telex(&slot.word, opts) {
                    changes.push(WordChange {
                        original: slot.word.clone(),
                        corrected: fixed.clone(),
                    });
                    slot.word = fixed;
                    modified_in_pass1[idx] = true;
                }
            } else if let Some(fixed) = crate::typo::repair_fast_typo_with_method(
                &slot.word,
                &slot.word,
                opts.modern_orthography,
                opts.teencode,
                InputMethod::Telex,
            ) {
                if fixed != slot.word {
                    changes.push(WordChange {
                        original: slot.word.clone(),
                        corrected: fixed.clone(),
                    });
                    slot.word = fixed;
                    modified_in_pass1[idx] = true;
                }
            }
        }

        // Pass 2: 2-word contextual repairs across single-space boundaries.
        for i in 0..run.len().saturating_sub(1) {
            let is_single_space = seps.get(i).is_some_and(|s| s == " ")
                && run[i].suffix.is_empty()
                && run[i + 1].prefix.is_empty();
            if !is_single_space {
                continue;
            }
            let w1_lower = run[i].word.to_lowercase();
            let w2_lower = run[i + 1].word.to_lowercase();
            if opts.learned_whitelist.contains(&w1_lower)
                || opts.learned_whitelist.contains(&w2_lower)
            {
                continue;
            }
            if let Some((fp, fc)) =
                predict_vi_context_pair(&run[i].word, &run[i + 1].word, opts.modern_orthography)
            {
                if fp != run[i].word {
                    if !modified_in_pass1[i] {
                        changes.push(WordChange {
                            original: run[i].word.clone(),
                            corrected: fp.clone(),
                        });
                    }
                    run[i].word = fp;
                }
                if fc != run[i + 1].word {
                    if !modified_in_pass1[i + 1] {
                        changes.push(WordChange {
                            original: run[i + 1].word.clone(),
                            corrected: fc.clone(),
                        });
                    }
                    run[i + 1].word = fc;
                }
            } else if let Some(&(_, _, _, fixed_cur)) = VI_TWO_WORD_CONTEXT_FIXES
                .iter()
                .find(|&&(p, c, fp, fc)| {
                    p == crate::predict::adjust_orthography(&run[i].word.to_lowercase(), false)
                        && c == crate::predict::adjust_orthography(
                            &run[i + 1].word.to_lowercase(),
                            false,
                        )
                        && p == fp
                        && c != fc
                })
            {
                let orig_lower = run[i + 1].word.to_ascii_lowercase();
                if !opts.learned_whitelist.contains(&orig_lower)
                    && !is_fst_english_word(&orig_lower)
                    && !is_protected_chat_abbrev(&run[i + 1].word.to_lowercase())
                {
                    let aligned = crate::predict::apply_case_pattern(
                        &run[i + 1].word,
                        &crate::predict::adjust_orthography(fixed_cur, opts.modern_orthography),
                    );
                    if aligned != run[i + 1].word {
                        if !modified_in_pass1[i + 1] {
                            changes.push(WordChange {
                                original: run[i + 1].word.clone(),
                                corrected: aligned.clone(),
                            });
                        }
                        run[i + 1].word = aligned;
                    }
                }
            }
        }

        for (i, slot) in run.iter().enumerate() {
            if i > 0 {
                if let Some(sep) = seps.get(i - 1) {
                    out.push_str(sep);
                }
            }
            out.push_str(&slot.prefix);
            out.push_str(&slot.word);
            out.push_str(&slot.suffix);
        }
        run.clear();
        seps.clear();
    };

    for span in spans {
        match span {
            ProofSpan::Immutable(s) => {
                if s == " " && !words_in_run.is_empty() && sep_between.len() + 1 == words_in_run.len() {
                    sep_between.push(" ".to_string());
                } else {
                    let trailing_space = if sep_between.len() == words_in_run.len() && !sep_between.is_empty() {
                        sep_between.pop()
                    } else {
                        None
                    };
                    flush_run(&mut words_in_run, &mut sep_between, &mut output, &mut changes);
                    if let Some(sp) = trailing_space {
                        output.push_str(&sp);
                    }
                    output.push_str(s);
                }
            }
            ProofSpan::Mutable(s) => {
                let (pre, word, suf) = split_word_punct(s);
                if word.is_empty() {
                    let trailing_space =
                        if sep_between.len() == words_in_run.len() && !sep_between.is_empty() {
                            sep_between.pop()
                        } else {
                            None
                        };
                    flush_run(&mut words_in_run, &mut sep_between, &mut output, &mut changes);
                    if let Some(sp) = trailing_space {
                        output.push_str(&sp);
                    }
                    output.push_str(s);
                } else {
                    words_in_run.push(PendingWord {
                        prefix: pre.to_string(),
                        word: word.to_string(),
                        suffix: suf.to_string(),
                    });
                }
            }
        }
    }

    let trailing_space = if sep_between.len() == words_in_run.len() && !sep_between.is_empty() {
        sep_between.pop()
    } else {
        None
    };
    flush_run(&mut words_in_run, &mut sep_between, &mut output, &mut changes);
    if let Some(sp) = trailing_space {
        output.push_str(&sp);
    }

    ProofreadResult { output, changes }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizer_freezes_code_paths_part_numbers_and_acronyms() {
        let input = "Kiểm tra `truongwf` tại C:\\Users\\dev/app --flag $PATH R760xs ME5024 XGS3100 v1.9.0 192.168.1.0/24 100.000đ $50 20/12/2026 NAS VLAN RAID SLA VAT.\r\n```rust\nlet x = truongwf;\n```";
        let res = proofread_text(input, &ProofreadOptions::default());
        assert_eq!(res.output, input);
        assert!(res.changes.is_empty());
    }

    #[test]
    fn proofread_fixes_typos_and_context_while_preserving_layout() {
        let input = "- bôk tronh lênj cungz ngươid\r\n- so sáng đặt biết bửa nay chia sẽ phát triễn sữa lỗi điểm yêu chìa hóa\r\n- truongwf tieengs viecj ddiemr\r\n- mail fix for docs R760xs NAS k ko đc oke";
        let res = proofread_text(input, &ProofreadOptions::default());
        assert_eq!(
            res.output,
            "- bộ trong lệnh cũng người\r\n- so sánh đặc biệt bữa nay chia sẻ phát triển sửa lỗi điểm yếu chìa khóa\r\n- trường tiếng việc điểm\r\n- mail fix for docs R760xs NAS k ko đc oke"
        );
        assert!(!res.changes.is_empty());
    }
}
