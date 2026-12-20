//! Compressed Sorted Front-Coded Block Dictionary for English + IT/Dev/Infra terms.
//!
//! Zero `unsafe`, zero heap allocation on lookup, `< 0.01 ms` binary-search + block scan.
//! Embedded directly into `.rdata` via `include_bytes!` so Windows shares the read-only pages
//! across all processes loading `vnkr_tsf_1_9_0.dll`.

use std::cmp::Ordering;

static DICT_BYTES: &[u8] = include_bytes!("en_dict_data.bin");
const HEADER_LEN: usize = 16;

#[inline]
fn read_u32_le(bytes: &[u8], off: usize) -> Option<u32> {
    let slice = bytes.get(off..off + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[inline]
fn block_count() -> usize {
    if DICT_BYTES.len() < HEADER_LEN || &DICT_BYTES[..4] != b"VKFD" {
        return 0;
    }
    read_u32_le(DICT_BYTES, 12).unwrap_or(0) as usize
}

pub fn dict_word_count() -> usize {
    if DICT_BYTES.len() < HEADER_LEN || &DICT_BYTES[..4] != b"VKFD" {
        return 0;
    }
    read_u32_le(DICT_BYTES, 8).unwrap_or(0) as usize
}

fn block_offset(block_idx: usize) -> Option<usize> {
    let off = read_u32_le(DICT_BYTES, HEADER_LEN + block_idx * 4)? as usize;
    (off < DICT_BYTES.len()).then_some(off)
}

fn first_word_of_block(block_idx: usize) -> Option<&'static [u8]> {
    let off = block_offset(block_idx)?;
    let _count = *DICT_BYTES.get(off)?;
    let plen = *DICT_BYTES.get(off + 1)?;
    if plen != 0 {
        return None;
    }
    let slen = *DICT_BYTES.get(off + 2)? as usize;
    DICT_BYTES.get(off + 3..off + 3 + slen)
}

/// Binary-search + prefix-delta scan for an ASCII lowercase word (`2..=48` bytes).
pub fn is_fst_english_word(word_lower: &str) -> bool {
    let target = word_lower.as_bytes();
    if target.len() < 2 || target.len() > 48 || !target.iter().all(|b| b.is_ascii_lowercase()) {
        return false;
    }
    let n_blocks = block_count();
    if n_blocks == 0 {
        return false;
    }

    // Binary search last block whose first word <= target.
    let mut lo = 0usize;
    let mut hi = n_blocks;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let Some(first) = first_word_of_block(mid) else {
            return false;
        };
        match first.cmp(target) {
            Ordering::Equal => return true,
            Ordering::Less => lo = mid + 1,
            Ordering::Greater => hi = mid,
        }
    }
    if lo == 0 {
        return false;
    }
    let block_idx = lo - 1;
    let Some(mut pos) = block_offset(block_idx) else {
        return false;
    };
    let count = DICT_BYTES[pos] as usize;
    pos += 1;

    let mut buf = [0u8; 64];
    let mut cur_len = 0usize;

    for _ in 0..count {
        if pos + 2 > DICT_BYTES.len() {
            return false;
        }
        let plen = DICT_BYTES[pos] as usize;
        let slen = DICT_BYTES[pos + 1] as usize;
        pos += 2;
        if pos + slen > DICT_BYTES.len() || plen > cur_len || plen + slen > buf.len() {
            return false;
        }
        buf[plen..plen + slen].copy_from_slice(&DICT_BYTES[pos..pos + slen]);
        cur_len = plen + slen;
        pos += slen;

        match buf[..cur_len].cmp(target) {
            Ordering::Equal => return true,
            Ordering::Greater => return false,
            Ordering::Less => {}
        }
    }
    false
}

/// Case-insensitive convenience wrapper for callers holding mixed-case tokens.
#[inline]
pub fn is_fst_english_word_ci(word: &str) -> bool {
    if word.len() < 2 || word.len() > 48 || !word.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    let mut lower = [0u8; 48];
    for (i, b) in word.bytes().enumerate() {
        lower[i] = b.to_ascii_lowercase();
    }
    if let Ok(s) = core::str::from_utf8(&lower[..word.len()]) {
        is_fst_english_word(s)
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn fst_contains_core_english_and_it_terms() {
        assert!(dict_word_count() >= 5_000);
        for w in [
            "mail", "email", "gmail", "prompt", "fix", "for", "file", "code", "server", "ram",
            "port", "git", "push", "pull", "build", "test", "log", "logs", "docs", "nas", "sas",
            "bus", "tar", "var", "max", "ver", "xor", "box", "show", "flow", "ping", "vlan",
            "raid", "nvme", "proxmox", "vmware", "idrac", "iscsi", "systemd", "terraform",
            "supermicro", "fortigate", "wireshark", "kubernetes", "unikey", "evkey",
        ] {
            assert!(is_fst_english_word(w), "missing `{w}` in FST dict");
        }
        assert!(is_fst_english_word_ci("Mail"));
        assert!(is_fst_english_word_ci("VLAN"));
        assert!(is_fst_english_word_ci("NAS"));
        assert!(!is_fst_english_word("truongwf"));
        assert!(!is_fst_english_word("tieengs"));
        assert!(!is_fst_english_word("ddiemr"));
        assert!(!is_fst_english_word("zzzzqqq"));
    }

    #[test]
    fn fst_lookup_is_well_under_0_1_ms() {
        let probes = ["mail", "server", "proxmox", "terraform", "nvme", "truongwf", "kubernetes"];
        let t0 = Instant::now();
        let iters = 10_000;
        let mut hits = 0usize;
        for _ in 0..iters {
            for p in probes {
                if is_fst_english_word(p) {
                    hits += 1;
                }
            }
        }
        let avg_us = t0.elapsed().as_secs_f64() * 1_000_000.0 / (iters * probes.len()) as f64;
        assert!(hits > 0);
        assert!(avg_us < 100.0, "average lookup {avg_us:.3} us exceeded 100 us");
    }
}
