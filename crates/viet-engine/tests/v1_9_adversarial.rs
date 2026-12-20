//! Adversarial QA Test Suite for VNKR v1.9.0 (Mốc 3.6).
//!
//! Attacks:
//! 1. `CF_HTML`: UTF-8 multi-byte Vietnamese across tag boundaries, nested `<code>`/`<pre>`/`<kbd>`,
//!    `href`/`src` containing typo-like strings, malformed headers/offsets, unclosed comments/tags.
//! 2. Masking Tokenizer: unclosed code blocks, mixed Windows/POSIX paths, URLs with query strings,
//!    hardware part numbers (`R760xs`, `ME5024`, `XGS3100`), CIDRs, currencies, dates, acronyms.
//! 3. Proofread Safety Invariants: English/IT overlap words, chat abbrevs, learned whitelist,
//!    exact `\r\n` vs `\n` preservation, `tiếng việc` not falsely overwritten to `tiếng việt`.

use viet_engine::cf_html::{rewrite_cf_html, CfHtmlOutcome};
use viet_engine::proofread::{proofread_text, ProofreadOptions};

fn build_cf_html(before: &str, frag: &str, after: &str) -> Vec<u8> {
    let dummy = "Version:0.9\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\nStartFragment:0000000000\r\nEndFragment:0000000000\r\n";
    let sh = dummy.len();
    let sf = sh + before.len();
    let ef = sf + frag.len();
    let eh = ef + after.len();
    format!(
        "Version:0.9\r\nStartHTML:{sh:010}\r\nEndHTML:{eh:010}\r\nStartFragment:{sf:010}\r\nEndFragment:{ef:010}\r\n{before}{frag}{after}"
    )
    .into_bytes()
}

fn parse_offset(full: &str, key: &str) -> usize {
    full.lines()
        .find_map(|l| l.trim().strip_prefix(key))
        .expect("missing header key")
        .trim()
        .parse()
        .expect("bad offset")
}

#[test]
fn adv_cf_html_utf8_nested_code_pre_href_and_exact_offsets() {
    let before = "<html><body><!--StartFragment-->";
    let after = "<!--EndFragment--></body></html>";
    let frag = "<div><b>Chào bạn:</b> cần <a href=\"https://vendor.vn/sữa-lỗi?q=truongwf\" title=\"bôk\">sữa lỗi</a> và <pre><code>bôk tronh truongwf</code></pre> trên <kbd>R760xs</kbd> — rất đặt biết!</div>";
    let raw = build_cf_html(before, frag, after);

    let outcome = rewrite_cf_html(&raw, &ProofreadOptions::default());
    let CfHtmlOutcome::Rewritten { cf_html, changes } = outcome else {
        panic!("expected Rewritten, got {outcome:?}");
    };
    assert!(changes.len() >= 2);
    let s = std::str::from_utf8(&cf_html).expect("valid utf-8");
    let sh = parse_offset(s, "StartHTML:");
    let eh = parse_offset(s, "EndHTML:");
    let sf = parse_offset(s, "StartFragment:");
    let ef = parse_offset(s, "EndFragment:");

    assert_eq!(eh, cf_html.len());
    assert!(s.is_char_boundary(sh) && s.is_char_boundary(eh));
    assert!(s.is_char_boundary(sf) && s.is_char_boundary(ef));
    assert_eq!(
        &s[sf..ef],
        "<div><b>Chào bạn:</b> cần <a href=\"https://vendor.vn/sữa-lỗi?q=truongwf\" title=\"bôk\">sửa lỗi</a> và <pre><code>bôk tronh truongwf</code></pre> trên <kbd>R760xs</kbd> — rất đặc biệt!</div>"
    );
}

#[test]
fn adv_cf_html_bad_headers_and_unclosed_markup_fallback() {
    // Non-UTF-8 bytes
    assert_eq!(
        rewrite_cf_html(&[0xff, 0xfe, 0x00], &ProofreadOptions::default()),
        CfHtmlOutcome::FallbackToDiffPopup
    );
    // Out-of-bounds offset
    let bad_off = b"Version:0.9\r\nStartHTML:0000000010\r\nEndHTML:0000009999\r\nStartFragment:0000000020\r\nEndFragment:0000000030\r\n<html>";
    assert_eq!(
        rewrite_cf_html(bad_off, &ProofreadOptions::default()),
        CfHtmlOutcome::FallbackToDiffPopup
    );
    // Unclosed HTML comment
    let unclosed_comment = build_cf_html("<html>", "<p>sữa lỗi <!-- dangling", "</html>");
    assert_eq!(
        rewrite_cf_html(&unclosed_comment, &ProofreadOptions::default()),
        CfHtmlOutcome::FallbackToDiffPopup
    );
    // Inside <code> with typo only -> Unchanged
    let code_only = build_cf_html("<html>", "<code>sữa lỗi bôk tronh</code>", "</html>");
    assert_eq!(
        rewrite_cf_html(&code_only, &ProofreadOptions::default()),
        CfHtmlOutcome::Unchanged
    );
}

#[test]
fn adv_cf_html_entities_preserved_safely() {
    let raw = build_cf_html(
        "<html>",
        "<p>A &amp; B: cần&nbsp;sữa lỗi &lt;tag&gt;</p>",
        "</html>",
    );
    let outcome = rewrite_cf_html(&raw, &ProofreadOptions::default());
    let CfHtmlOutcome::Rewritten { cf_html, .. } = outcome else {
        panic!("expected Rewritten, got {outcome:?}");
    };
    let s = std::str::from_utf8(&cf_html).expect("utf-8");
    let sf = parse_offset(s, "StartFragment:");
    let ef = parse_offset(s, "EndFragment:");
    assert_eq!(
        &s[sf..ef],
        "<p>A &amp; B: cần&nbsp;sửa lỗi &lt;tag&gt;</p>"
    );
}

#[test]
fn adv_masking_unclosed_code_fence_and_dense_infra_tokens() {
    let input = "Báo cáo 20/12/2026:\r\n  - Server: R760xs, ME5024, XGS3100\n  - IP: 192.168.10.0/24, giá 150.000.000đ ($5,900)\r\n  - Path: C:\\Program Files\\VNKR\\vnkr_tsf_1_9_0.dll & /var/log/syslog\r\n  - CLI: `--silent` `$PATH` `%LOCALAPPDATA%` https://github.com/MTfixbug/VNKR?tab=releases\r\n  - Check mail, docs, fix, for, tar, var, sas, bus, NAS, VLAN, RAID, SLA, VAT.\r\n```powershell\nGet-FileHash bôk tronh truongwf";
    let res = proofread_text(input, &ProofreadOptions::default());
    assert_eq!(res.output, input);
    assert!(res.changes.is_empty());
}

#[test]
fn adv_learned_whitelist_blocks_correction_in_proofread() {
    let mut opts = ProofreadOptions::default();
    opts.learned_whitelist.insert("truongwf".to_string());
    opts.learned_whitelist.insert("tronh".to_string());
    opts.learned_whitelist.insert("sữa".to_string());
    let res = proofread_text("Giữ nguyên truongwf, tronh và sữa lỗi nhưng sửa bôk.", &opts);
    assert_eq!(res.output, "Giữ nguyên truongwf, tronh và sữa lỗi nhưng sửa bộ.");
}

#[test]
fn adv_trailing_colon_words_repaired_while_paths_and_times_stay_frozen() {
    let res = proofread_text(
        "Lưu ý: trườgn: bôk: lúc 10:30 tại C:\\Users\\dev",
        &ProofreadOptions::default(),
    );
    assert_eq!(res.output, "Lưu ý: trường: bộ: lúc 10:30 tại C:\\Users\\dev");
}

#[test]
fn adv_cf_html_preserves_source_url_and_blocks_nul_entity() {
    let before = "<html><body>";
    let frag = "<p>Kiểm tra&#0; sữa lỗi</p>";
    let after = "</body></html>";
    let src_line = "SourceURL:https://mail.google.com/mail/u/0/#inbox\r\n";
    let dummy = format!(
        "Version:0.9\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\nStartFragment:0000000000\r\nEndFragment:0000000000\r\n{src_line}"
    );
    let sh = dummy.len();
    let sf = sh + before.len();
    let ef = sf + frag.len();
    let eh = ef + after.len();
    let raw = format!(
        "Version:0.9\r\nStartHTML:{sh:010}\r\nEndHTML:{eh:010}\r\nStartFragment:{sf:010}\r\nEndFragment:{ef:010}\r\n{src_line}{before}{frag}{after}"
    )
    .into_bytes();

    let CfHtmlOutcome::Rewritten { cf_html, .. } = rewrite_cf_html(&raw, &ProofreadOptions::default())
    else {
        panic!("expected Rewritten");
    };
    assert!(!cf_html.contains(&0u8), "NUL byte leaked from &#0; entity!");
    let s = std::str::from_utf8(&cf_html).expect("utf-8");
    assert!(s.contains(src_line), "SourceURL header dropped!");
    let sf2 = parse_offset(s, "StartFragment:");
    let ef2 = parse_offset(s, "EndFragment:");
    assert_eq!(parse_offset(s, "EndHTML:"), cf_html.len());
    assert!(s[sf2..ef2].contains("sửa lỗi"));
}
