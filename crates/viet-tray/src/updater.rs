//! WinHTTP GitHub Releases auto-update checker and UAC installer launcher for VNKR.

use std::ffi::c_void;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
    WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;

pub const GITHUB_LATEST_API_URL: &str =
    "https://api.github.com/repos/MTfixbug/VNKR/releases/latest";
pub const GITHUB_RELEASES_FALLBACK: &str = "https://github.com/MTfixbug/VNKR/releases";

const MAX_JSON_BYTES: usize = 512 * 1024;
const MAX_CHECKSUM_BYTES: usize = 64 * 1024;
const MAX_INSTALLER_BYTES: usize = 32 * 1024 * 1024;
const MIN_INSTALLER_BYTES: usize = 100 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub download_url: Option<String>,
    pub checksum_url: Option<String>,
    pub release_url: String,
}

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn parse_semver(tag: &str) -> Option<(u32, u32, u32)> {
    let trimmed = tag.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?.trim();
    if core.is_empty() {
        return None;
    }
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next()?.parse::<u32>().ok()?;
    let patch = match parts.next() {
        Some(p) => p.parse::<u32>().ok()?,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(remote_tag: &str, current: &str) -> bool {
    match (parse_semver(remote_tag), parse_semver(current)) {
        (Some(remote), Some(local)) => remote > local,
        _ => false,
    }
}

pub fn parse_https_url(url: &str) -> Option<(String, u16, String)> {
    let rest = url.strip_prefix("https://")?;
    if rest.is_empty() {
        return None;
    }
    let (authority, path_raw) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p_str)) if !h.is_empty() => {
            let port = p_str.parse::<u16>().ok()?;
            (h, port)
        }
        _ => (authority, 443u16),
    };
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return None;
    }
    Some((host.to_string(), port, path_raw.to_string()))
}

pub fn is_trusted_download_url(url: &str) -> bool {
    let Some((host, _port, path)) = parse_https_url(url) else {
        return false;
    };
    if path.is_empty() || path == "/" {
        return false;
    }
    let lower_host = host.to_ascii_lowercase();
    let lower_path = path.to_ascii_lowercase();
    if lower_host == "github.com" {
        return lower_path.starts_with("/mtfixbug/vnkr/");
    }
    if lower_host == "api.github.com" {
        return lower_path.starts_with("/repos/mtfixbug/vnkr/");
    }
    lower_host == "objects.githubusercontent.com"
        || lower_host == "release-assets.githubusercontent.com"
}

pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4,
        0xab1c_5ed5, 0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe,
        0x9bdc_06a7, 0xc19b_f174, 0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f,
        0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da, 0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7,
        0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967, 0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc,
        0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85, 0xa2bf_e8a1, 0xa81a_664b,
        0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070, 0x19a4_c116,
        0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
        0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7,
        0xc671_78f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];

    let bit_len = (data.len() as u64).saturating_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, &chunk) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(chunk);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    use std::fmt::Write as _;
    let mut out = String::with_capacity(64);
    for word in h {
        let _ = write!(out, "{word:08x}");
    }
    out
}

pub fn parse_sha256sums_for(content: &str, filename: &str) -> Option<String> {
    let target = filename.trim().to_ascii_lowercase();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name_raw) = parts.next() else {
            continue;
        };
        let clean_name = name_raw.trim_start_matches('*').to_ascii_lowercase();
        if clean_name == target && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn find_json_strings_by_key(json: &str, key: &str) -> Vec<String> {
    let mut results = Vec::new();
    let needle = format!("\"{key}\"");
    let bytes = json.as_bytes();
    let mut pos = 0usize;

    while let Some(rel) = json[pos..].find(&needle) {
        let after_key = pos + rel + needle.len();
        pos = after_key;
        let mut idx = after_key;
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx >= bytes.len() || bytes[idx] != b':' {
            continue;
        }
        idx += 1;
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx >= bytes.len() || bytes[idx] != b'"' {
            continue;
        }
        idx += 1;

        let mut out = String::new();
        let mut chars = json[idx..].char_indices();
        let mut closed = false;
        while let Some((off, ch)) = chars.next() {
            if ch == '"' {
                pos = idx + off + 1;
                closed = true;
                break;
            }
            if ch == '\\' {
                match chars.next() {
                    Some((_, '/')) => out.push('/'),
                    Some((_, '\\')) => out.push('\\'),
                    Some((_, '"')) => out.push('"'),
                    Some((_, 'n')) => out.push('\n'),
                    Some((_, 'r')) => out.push('\r'),
                    Some((_, 't')) => out.push('\t'),
                    Some((_, other)) => out.push(other),
                    None => break,
                }
            } else {
                out.push(ch);
            }
        }
        if closed {
            results.push(out);
        }
    }
    results
}

pub fn parse_github_release_json(json: &str) -> Option<ReleaseInfo> {
    let tag_name = find_json_strings_by_key(json, "tag_name").into_iter().next()?;
    let (maj, min, pat) = parse_semver(&tag_name)?;
    let version = format!("{maj}.{min}.{pat}");

    let release_url = find_json_strings_by_key(json, "html_url")
        .into_iter()
        .find(|u| is_trusted_download_url(u))
        .unwrap_or_else(|| GITHUB_RELEASES_FALLBACK.to_string());

    let urls = find_json_strings_by_key(json, "browser_download_url");
    let download_url = urls
        .iter()
        .find(|u| is_trusted_download_url(u) && u.to_ascii_lowercase().ends_with("vnkr-setup.exe"))
        .cloned();
    let checksum_url = urls
        .into_iter()
        .find(|u| is_trusted_download_url(u) && u.to_ascii_lowercase().ends_with("sha256sums.txt"));

    Some(ReleaseInfo {
        version,
        download_url,
        checksum_url,
        release_url,
    })
}

struct HInternet(*mut c_void);

impl Drop for HInternet {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

struct WinHttpResponse {
    status_code: u32,
    body: Vec<u8>,
}

fn winhttp_get(
    url: &str,
    extra_headers: Option<&str>,
    max_bytes: usize,
) -> Result<WinHttpResponse, String> {
    let (host, port, path) =
        parse_https_url(url).ok_or_else(|| format!("URL HTTPS không hợp lệ: {url}"))?;

    let ua_w = to_wide_nul(&format!("VNKR/{}", env!("CARGO_PKG_VERSION")));
    let session = HInternet(unsafe {
        WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    });
    if session.0.is_null() {
        return Err("Không khởi tạo được kết nối WinHTTP.".to_string());
    }

    unsafe {
        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 20_000);
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP.to_ne_bytes();
        let _ = WinHttpSetOption(
            Some(session.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy),
        );
        let tls_only =
            (WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3).to_ne_bytes();
        let _ = WinHttpSetOption(
            Some(session.0),
            WINHTTP_OPTION_SECURE_PROTOCOLS,
            Some(&tls_only),
        );
    }

    let host_w = to_wide_nul(&host);
    let conn = HInternet(unsafe { WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), port, 0) });
    if conn.0.is_null() {
        return Err(format!("Không kết nối được tới {host}."));
    }

    let verb_w = to_wide_nul("GET");
    let path_w = to_wide_nul(&path);
    let req = HInternet(unsafe {
        WinHttpOpenRequest(
            conn.0,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    });
    if req.0.is_null() {
        return Err("Không tạo được yêu cầu HTTPS.".to_string());
    }

    let hdr_slice = extra_headers.map(|h| h.encode_utf16().collect::<Vec<u16>>());
    unsafe {
        WinHttpSendRequest(req.0, hdr_slice.as_deref(), None, 0, 0, 0)
            .map_err(|e| format!("Gửi yêu cầu cập nhật thất bại: {e}"))?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut())
            .map_err(|e| format!("Không nhận được phản hồi cập nhật: {e}"))?;
    }

    let mut status_code = 0u32;
    let mut status_len = std::mem::size_of::<u32>() as u32;
    let mut index = 0u32;
    unsafe {
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut c_void),
            &mut status_len,
            &mut index,
        )
        .map_err(|e| format!("Không đọc được mã HTTP: {e}"))?;
    }

    let mut body = Vec::new();
    if status_code == 200 {
        let mut chunk = [0u8; 8192];
        loop {
            let mut read = 0u32;
            unsafe {
                WinHttpReadData(
                    req.0,
                    chunk.as_mut_ptr() as *mut c_void,
                    chunk.len() as u32,
                    &mut read,
                )
                .map_err(|e| format!("Lỗi đọc dữ liệu tải về: {e}"))?;
            }
            if read == 0 {
                break;
            }
            if body.len().saturating_add(read as usize) > max_bytes {
                return Err("Dữ liệu tải về vượt quá giới hạn an toàn cho phép.".to_string());
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }
    }

    Ok(WinHttpResponse { status_code, body })
}

pub fn check_latest_release(current_version: &str) -> Result<Option<ReleaseInfo>, String> {
    let resp = winhttp_get(
        GITHUB_LATEST_API_URL,
        Some("Accept: application/vnd.github+json\r\n"),
        MAX_JSON_BYTES,
    )?;

    if resp.status_code == 404 {
        return Ok(None);
    }
    if resp.status_code != 200 {
        return Err(format!(
            "Máy chủ GitHub trả về HTTP {}.",
            resp.status_code
        ));
    }

    let json = String::from_utf8(resp.body)
        .map_err(|_| "Phản hồi JSON cập nhật không đúng chuẩn UTF-8.".to_string())?;
    let info = parse_github_release_json(&json)
        .ok_or_else(|| "Không phân tích được thông tin phiên bản từ GitHub.".to_string())?;

    if is_newer_version(&info.version, current_version) {
        Ok(Some(info))
    } else {
        Ok(None)
    }
}

fn open_url_in_browser(url: &str) -> Result<(), String> {
    if !is_trusted_download_url(url) {
        return Err("Liên kết phát hành không thuộc tên miền GitHub hợp lệ.".to_string());
    }
    let op_w = to_wide_nul("open");
    let url_w = to_wide_nul(url);
    let res = unsafe {
        ShellExecuteW(
            HWND::default(),
            PCWSTR(op_w.as_ptr()),
            PCWSTR(url_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOW,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err("Không mở được trình duyệt tới trang phát hành.".to_string());
    }
    Ok(())
}

pub fn download_and_launch_installer(info: &ReleaseInfo) -> Result<(), String> {
    let Some(url) = &info.download_url else {
        return open_url_in_browser(&info.release_url);
    };
    let Some(sum_url) = &info.checksum_url else {
        return Err("Bản phát hành thiếu SHA256SUMS.txt nên từ chối tự động cài đặt để đảm bảo bảo mật.".to_string());
    };
    if !is_trusted_download_url(url) || !is_trusted_download_url(sum_url) {
        return Err("Liên kết tải bộ cài không thuộc nguồn GitHub tin cậy.".to_string());
    }

    let sum_resp = winhttp_get(sum_url, None, MAX_CHECKSUM_BYTES)?;
    if sum_resp.status_code != 200 {
        return Err(format!(
            "Không tải được SHA256SUMS.txt (HTTP {}).",
            sum_resp.status_code
        ));
    }
    let sum_txt = String::from_utf8(sum_resp.body)
        .map_err(|_| "Tệp SHA256SUMS.txt không đúng chuẩn UTF-8.".to_string())?;
    let expected_hash = parse_sha256sums_for(&sum_txt, "VNKR-Setup.exe")
        .ok_or_else(|| "Không tìm thấy mã SHA-256 của VNKR-Setup.exe trong SHA256SUMS.txt.".to_string())?;

    let resp = winhttp_get(url, None, MAX_INSTALLER_BYTES)?;
    if resp.status_code != 200 {
        return Err(format!("Tải bộ cài thất bại (HTTP {}).", resp.status_code));
    }
    if resp.body.len() < MIN_INSTALLER_BYTES || !resp.body.starts_with(b"MZ") {
        return Err("Tệp tải về không phải bộ cài Windows PE hợp lệ.".to_string());
    }
    let actual_hash = sha256_hex(&resp.body);
    if actual_hash != expected_hash {
        return Err(format!(
            "CẢNH BÁO BẢO MẬT: SHA-256 bộ cài tải về không khớp ({actual_hash} != {expected_hash}). Đã hủy cài đặt."
        ));
    }

    let sanitized_ver: String = info
        .version
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' })
        .collect();
    let updates_dir = viet_config::data_dir().join("updates");
    fs::create_dir_all(&updates_dir)
        .map_err(|e| format!("Không tạo được thư mục cập nhật: {e}"))?;
    let dst_path: PathBuf = updates_dir.join(format!("VNKR-Setup-{sanitized_ver}.exe"));
    let tmp_path: PathBuf = updates_dir.join(format!("VNKR-Setup-{sanitized_ver}.exe.tmp"));

    {
        let mut f = fs::File::create(&tmp_path)
            .map_err(|e| format!("Không tạo được tệp tạm cài đặt: {e}"))?;
        f.write_all(&resp.body)
            .map_err(|e| format!("Không ghi được tệp cài đặt: {e}"))?;
        f.flush()
            .map_err(|e| format!("Không đồng bộ được tệp cài đặt: {e}"))?;
    }
    if dst_path.exists() {
        let _ = fs::remove_file(&dst_path);
    }
    fs::rename(&tmp_path, &dst_path)
        .map_err(|e| format!("Không lưu được tệp bộ cài mới: {e}"))?;

    let verb_w = to_wide_nul("runas");
    let exe_w = to_wide_nul(&dst_path.to_string_lossy());
    let args_w = to_wide_nul("--install --silent");
    let res = unsafe {
        ShellExecuteW(
            HWND::default(),
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(exe_w.as_ptr()),
            PCWSTR(args_w.as_ptr()),
            PCWSTR::null(),
            SW_SHOW,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err("Không khởi chạy được trình cài đặt (hoặc người dùng đã hủy UAC).".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_and_comparison() {
        assert_eq!(parse_semver("v1.6.7"), Some((1, 6, 7)));
        assert_eq!(parse_semver("1.6.6"), Some((1, 6, 6)));
        assert_eq!(parse_semver("V2.0"), Some((2, 0, 0)));
        assert_eq!(parse_semver("v1.7.0-rc1"), Some((1, 7, 0)));
        assert_eq!(parse_semver("bad"), None);

        assert!(is_newer_version("v1.6.7", "1.6.6"));
        assert!(is_newer_version("v2.0.0", "1.6.6"));
        assert!(!is_newer_version("v1.6.6", "1.6.6"));
        assert!(!is_newer_version("v1.6.5", "1.6.6"));
    }

    #[test]
    fn trusted_download_url_checks_https_and_github_hosts() {
        assert!(is_trusted_download_url(
            "https://github.com/MTfixbug/VNKR/releases/download/v1.6.7/VNKR-Setup.exe"
        ));
        assert!(is_trusted_download_url(
            "https://objects.githubusercontent.com/github-production-release-asset-2e65be/VNKR-Setup.exe"
        ));
        assert!(is_trusted_download_url(
            "https://release-assets.githubusercontent.com/some/path/VNKR-Setup.exe"
        ));
        assert!(!is_trusted_download_url(
            "https://github.com/attacker/evil/releases/download/v1.0/VNKR-Setup.exe"
        ));
        assert!(!is_trusted_download_url(
            "http://github.com/MTfixbug/VNKR/releases/download/v1.6.7/VNKR-Setup.exe"
        ));
        assert!(!is_trusted_download_url(
            "https://evil.example.com/VNKR-Setup.exe"
        ));
        assert!(!is_trusted_download_url(
            "https://github.com@evil.example.com/VNKR-Setup.exe"
        ));
    }

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn parse_sha256sums_extracts_installer_hash() {
        let body = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  other.txt\n\
                    9EFCF5A411DDB1A3C477CE249E61C576328EB67B4FE9D9A5C7F88B6AD49646F6  VNKR-Setup.exe\n";
        assert_eq!(
            parse_sha256sums_for(body, "VNKR-Setup.exe").as_deref(),
            Some("9efcf5a411ddb1a3c477ce249e61c576328eb67b4fe9d9a5c7f88b6ad49646f6")
        );
        assert_eq!(parse_sha256sums_for(body, "missing.exe"), None);
    }

    #[test]
    fn parses_github_release_json_payload() {
        let sample = r#"{
          "html_url": "https:\/\/github.com\/MTfixbug\/VNKR\/releases\/tag\/v1.6.7",
          "tag_name": "v1.6.7",
          "assets": [
            {
              "name": "SHA256SUMS.txt",
              "browser_download_url": "https://github.com/MTfixbug/VNKR/releases/download/v1.6.7/SHA256SUMS.txt"
            },
            {
              "name": "VNKR-Setup.exe",
              "browser_download_url": "https:\/\/github.com\/MTfixbug\/VNKR\/releases\/download\/v1.6.7\/VNKR-Setup.exe"
            }
          ]
        }"#;

        let parsed = parse_github_release_json(sample).expect("parse sample release json");
        assert_eq!(parsed.version, "1.6.7");
        assert_eq!(
            parsed.release_url,
            "https://github.com/MTfixbug/VNKR/releases/tag/v1.6.7"
        );
        assert_eq!(
            parsed.checksum_url.as_deref(),
            Some("https://github.com/MTfixbug/VNKR/releases/download/v1.6.7/SHA256SUMS.txt")
        );
        assert_eq!(
            parsed.download_url.as_deref(),
            Some("https://github.com/MTfixbug/VNKR/releases/download/v1.6.7/VNKR-Setup.exe")
        );
    }
}
