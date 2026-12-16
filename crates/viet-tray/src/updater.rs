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
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOW;

pub const GITHUB_LATEST_API_URL: &str =
    "https://api.github.com/repos/MTfixbug/VNKR/releases/latest";
pub const GITHUB_RELEASES_FALLBACK: &str = "https://github.com/MTfixbug/VNKR/releases";

const MAX_JSON_BYTES: usize = 512 * 1024;
const MAX_INSTALLER_BYTES: usize = 32 * 1024 * 1024;
const MIN_INSTALLER_BYTES: usize = 100 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub download_url: Option<String>,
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
    let lower = host.to_ascii_lowercase();
    lower == "github.com"
        || lower.ends_with(".github.com")
        || lower == "objects.githubusercontent.com"
        || lower == "release-assets.githubusercontent.com"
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

    let download_url = find_json_strings_by_key(json, "browser_download_url")
        .into_iter()
        .find(|u| is_trusted_download_url(u) && u.to_ascii_lowercase().ends_with("vnkr-setup.exe"));

    Some(ReleaseInfo {
        version,
        download_url,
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
    if !is_trusted_download_url(url) {
        return Err("Liên kết tải bộ cài không thuộc nguồn GitHub tin cậy.".to_string());
    }

    let resp = winhttp_get(url, None, MAX_INSTALLER_BYTES)?;
    if resp.status_code != 200 {
        return Err(format!("Tải bộ cài thất bại (HTTP {}).", resp.status_code));
    }
    if resp.body.len() < MIN_INSTALLER_BYTES || !resp.body.starts_with(b"MZ") {
        return Err("Tệp tải về không phải bộ cài Windows PE hợp lệ.".to_string());
    }

    let sanitized_ver: String = info
        .version
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' })
        .collect();
    let dst_path: PathBuf = std::env::temp_dir().join(format!("VNKR-Setup-{sanitized_ver}.exe"));
    let tmp_path: PathBuf =
        std::env::temp_dir().join(format!("VNKR-Setup-{sanitized_ver}.exe.tmp"));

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
            parsed.download_url.as_deref(),
            Some("https://github.com/MTfixbug/VNKR/releases/download/v1.6.7/VNKR-Setup.exe")
        );
    }
}
