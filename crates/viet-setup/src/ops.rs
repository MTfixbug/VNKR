//! Self-extracting install/uninstall engine for VietRustIME.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, LPARAM, WPARAM};
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::System::Threading::{
    OpenProcess, TerminateProcess, CREATE_NO_WINDOW, PROCESS_TERMINATE,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};

include!(concat!(env!("OUT_DIR"), "/payloads.rs"));

pub const APP_NAME: &str = "VNKR";
pub const APP_VERSION: &str = "1.9.1";
pub const CLSID_STR: &str = "{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}";
pub const PROFILE_GUID_STR: &str = "{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E602}";
const LEGACY_CLSID_STR: &str = "{9B4F2C1A-7E83-4D59-A6C1-3F2B8D90E101}";
const ILOT_UNINSTALL: u32 = 0x0000_0001;
const KEYBOARD_SUBSTITUTES_SUBKEY: &str = r"Keyboard Layout\Substitutes";

#[link(name = "input")]
extern "system" {
    fn InstallLayoutOrTip(psz: *const u16, dw_flags: u32) -> i32;
}

fn ensure_vnkr_tip_installed() {
    let tip_str = format!("042A:{CLSID_STR}{PROFILE_GUID_STR}");
    // 1. Bind HKCU\Keyboard Layout\Substitutes "0000042a" -> "00000409" (US QWERTY).
    let _ = reg_set_sz(HKEY_CURRENT_USER, KEYBOARD_SUBSTITUTES_SUBKEY, Some("0000042a"), "00000409");
    let _ = reg_set_sz(HKEY_CURRENT_USER, KEYBOARD_SUBSTITUTES_SUBKEY, Some("0000042A"), "00000409");
    // 2. Persist VNKR TIP in Windows 11 WinUserLanguageList (without switching Display Language) & set as default IME.
    let ps_script = format!(
        "$tip = '{tip_str}'; \
         $list = Get-WinUserLanguageList; \
         $vi = $list | Where-Object {{ $_.LanguageTag -ieq 'vi' -or $_.LanguageTag -ieq 'vi-VN' }} | Select-Object -First 1; \
         if (-not $vi) {{ $vi = (New-WinUserLanguageList 'vi-VN')[0] }}; \
         $tips = New-Object 'System.Collections.Generic.List[string]'; \
         $tips.Add($tip); \
         foreach ($t in $vi.InputMethodTips) {{ \
           if ($t -ine $tip -and $t -ine '042A:0000042A') {{ $tips.Add($t) }} \
         }}; \
         $vi.InputMethodTips.Clear(); \
         foreach ($t in $tips) {{ $vi.InputMethodTips.Add($t) }}; \
         $final = New-Object 'System.Collections.Generic.List[Microsoft.InternationalSettings.Commands.WinUserLanguage]'; \
         $hasOther = $false; \
         foreach ($l in $list) {{ \
           if ($l.LanguageTag -ine 'vi' -and $l.LanguageTag -ine 'vi-VN') {{ $final.Add($l); $hasOther = $true }} \
         }}; \
         if ($hasOther) {{ $final.Add($vi) }} else {{ $final.Insert(0, $vi) }}; \
         Set-WinUserLanguageList $final -Force; \
         Set-WinDefaultInputMethodOverride -InputTip $tip"
    );
    let _ = run_hidden(
        &PathBuf::from("powershell.exe"),
        &[
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &ps_script,
        ],
    );
    // 3. Uninstall bare legacy Vietnamese layout 042A:0000042A & install/enable VNKR TSF TIP.
    let legacy_vi_w = to_wide_nul("042A:0000042A");
    let tip_w = to_wide_nul(&tip_str);
    unsafe {
        let _ = InstallLayoutOrTip(legacy_vi_w.as_ptr(), ILOT_UNINSTALL);
        let _ = InstallLayoutOrTip(tip_w.as_ptr(), 0);
    }
}

fn uninstall_vnkr_tip() {
    let tip_str = format!("042A:{CLSID_STR}{PROFILE_GUID_STR}");
    let tip_w = to_wide_nul(&tip_str);
    unsafe {
        let _ = InstallLayoutOrTip(tip_w.as_ptr(), ILOT_UNINSTALL);
    }
    let ps_script = format!(
        "$tip = '{tip_str}'; \
         $cur = Get-WinDefaultInputMethodOverride -ErrorAction SilentlyContinue; \
         if ($cur -and $cur.InputMethodTip -ieq $tip) {{ \
           Remove-ItemProperty -Path 'HKCU:\\Control Panel\\International\\User Profile' -Name 'InputMethodOverride' -ErrorAction SilentlyContinue \
         }}; \
         $list = Get-WinUserLanguageList; \
         $newList = New-Object 'System.Collections.Generic.List[Microsoft.InternationalSettings.Commands.WinUserLanguage]'; \
         foreach ($l in $list) {{ \
           $keep = New-Object 'System.Collections.Generic.List[string]'; \
           foreach ($t in $l.InputMethodTips) {{ if ($t -ine $tip) {{ $keep.Add($t) }} }}; \
           $l.InputMethodTips.Clear(); \
           foreach ($t in $keep) {{ $l.InputMethodTips.Add($t) }}; \
           if ($l.InputMethodTips.Count -gt 0) {{ $newList.Add($l) }} \
         }}; \
         if ($newList.Count -eq 0) {{ $newList = New-WinUserLanguageList 'en-US' }}; \
         Set-WinUserLanguageList $newList -Force"
    );
    let _ = run_hidden(
        &PathBuf::from("powershell.exe"),
        &[
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &ps_script,
        ],
    );
}

pub fn tsf_dll_filename() -> String {
    format!("vnkr_tsf_{}.dll", APP_VERSION.replace('.', "_"))
}

const CONFLICTING_IME_EXES: &[&str] = &[
    "Vikey.exe",
    "EVKey64.exe",
    "EVKey32.exe",
    "UniKeyNT.exe",
    "UniKey.exe",
    "VietType.exe",
];

const TRAY_CLASS: &str = "VNKRTrayClass";
const LEGACY_TRAY_CLASS: &str = "VietRustIMETrayClass";
const UNINSTALL_REG_SUBKEY: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\VNKR";
const LEGACY_UNINSTALL_REG_SUBKEY: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\VietRustIME";
const RUN_REG_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupMode {
    Gui,
    InstallSilent,
    Uninstall { silent: bool },
}

pub fn parse_args<I, S>(args: I) -> SetupMode
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut uninstall = false;
    let mut install = false;
    let mut silent = false;

    for raw in args {
        let arg = raw.as_ref().trim();
        if arg.eq_ignore_ascii_case("--uninstall")
            || arg.eq_ignore_ascii_case("/uninstall")
            || arg.eq_ignore_ascii_case("-u")
        {
            uninstall = true;
        } else if arg.eq_ignore_ascii_case("--install") || arg.eq_ignore_ascii_case("/install") {
            install = true;
        } else if arg.eq_ignore_ascii_case("--silent")
            || arg.eq_ignore_ascii_case("/s")
            || arg.eq_ignore_ascii_case("-s")
        {
            silent = true;
        }
    }

    if uninstall {
        SetupMode::Uninstall { silent }
    } else if install || silent {
        SetupMode::InstallSilent
    } else {
        SetupMode::Gui
    }
}

pub fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn install_dir() -> PathBuf {
    let base = std::env::var_os("ProgramFiles")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    base.join(APP_NAME)
}

pub fn is_installed() -> bool {
    let clsid_inproc = format!(r"SOFTWARE\Classes\CLSID\{CLSID_STR}\InProcServer32");
    let dir = install_dir();
    let has_dll = dir.join(tsf_dll_filename()).is_file()
        || fs::read_dir(&dir).ok().is_some_and(|entries| {
            entries.flatten().any(|e| {
                let p = e.path();
                p.is_file()
                    && p.file_name().and_then(|n| n.to_str()).is_some_and(|name| {
                        let l = name.to_ascii_lowercase();
                        l.starts_with("vnkr_tsf") && l.ends_with(".dll")
                    })
            })
        });
    has_dll && reg_key_exists(HKEY_LOCAL_MACHINE, &clsid_inproc)
}

pub fn estimated_size_kb() -> u32 {
    let total = VIET_TSF_DLL.len() + VIET_TRAY_EXE.len() + LOGO_ICO.len();
    ((total / 1024) as u32).max(1024)
}

fn system32_exe(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join(name)
}

fn windows_root() -> PathBuf {
    std::env::var_os("SystemRoot")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

fn schedule_delete_on_reboot(path: &Path) {
    let path_w = to_wide_nul(&path.to_string_lossy());
    unsafe {
        let _ = MoveFileExW(
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            MOVEFILE_DELAY_UNTIL_REBOOT,
        );
    }
}

pub fn write_file_replace_if_locked(path: &Path, data: &[u8]) -> Result<bool, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Không tạo được thư mục {}: {e}", parent.display()))?;
    }

    match fs::write(path, data) {
        Ok(()) => Ok(false),
        Err(orig_err) if path.exists() => {
            let millis = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("payload.bin");
            let backup = path.with_file_name(format!("{file_name}.old.{millis}"));
            fs::rename(path, &backup).map_err(|ren_err| {
                format!(
                    "Không ghi đè được {}: {orig_err} (đổi tên tạm thất bại: {ren_err})",
                    path.display()
                )
            })?;
            schedule_delete_on_reboot(&backup);
            fs::write(path, data)
                .map_err(|e| format!("Không ghi được {} sau khi đổi tên file cũ: {e}", path.display()))?;
            Ok(true)
        }
        Err(e) => Err(format!("Không ghi được {}: {e}", path.display())),
    }
}

struct HandleGuard(HANDLE);
impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0.0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

fn terminate_matching_processes(targets: &[&str]) {
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return;
    };
    let _snap_guard = HandleGuard(snap);

    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    if unsafe { Process32FirstW(snap, &mut entry) }.is_err() {
        return;
    }

    loop {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]);
        if targets.iter().any(|t| exe_name.eq_ignore_ascii_case(t)) {
            if let Ok(proc_handle) =
                unsafe { OpenProcess(PROCESS_TERMINATE, false, entry.th32ProcessID) }
            {
                let _proc_guard = HandleGuard(proc_handle);
                unsafe {
                    let _ = TerminateProcess(proc_handle, 0);
                }
            }
        }
        if unsafe { Process32NextW(snap, &mut entry) }.is_err() {
            break;
        }
    }
    thread::sleep(Duration::from_millis(150));
}

fn stop_tray_process() {
    for cls in [TRAY_CLASS, LEGACY_TRAY_CLASS] {
        let class_w = to_wide_nul(cls);
        let hwnd = unsafe { FindWindowW(PCWSTR(class_w.as_ptr()), PCWSTR::null()) };
        if let Ok(w) = hwnd {
            if !w.0.is_null() {
                unsafe {
                    let _ = PostMessageW(w, WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                thread::sleep(Duration::from_millis(200));
            }
        }
    }
    terminate_matching_processes(&["vnkr-tray.exe", "viet-tray.exe"]);
}

fn legacy_install_dir() -> PathBuf {
    let base = std::env::var_os("ProgramFiles")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    base.join("VietRustIME")
}

fn cleanup_legacy_vietrustime() {
    let legacy_dir = legacy_install_dir();
    if let Ok(entries) = fs::read_dir(&legacy_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            if let Some(fname) = p.file_name().and_then(|n| n.to_str()) {
                let lower = fname.to_ascii_lowercase();
                if lower.starts_with("viet_tsf") && lower.ends_with(".dll") {
                    let dll_str = p.to_string_lossy().to_string();
                    let _ = run_hidden(&system32_exe("regsvr32.exe"), &["/u", "/s", &dll_str]);
                }
            }
        }
    }

    reg_delete_value(HKEY_CURRENT_USER, RUN_REG_SUBKEY, "VietRustIME");
    reg_delete_tree(
        HKEY_LOCAL_MACHINE,
        &format!(r"SOFTWARE\Classes\CLSID\{LEGACY_CLSID_STR}"),
    );
    reg_delete_tree(
        HKEY_LOCAL_MACHINE,
        &format!(r"SOFTWARE\Microsoft\CTF\TIP\{LEGACY_CLSID_STR}"),
    );
    reg_delete_tree(HKEY_LOCAL_MACHINE, LEGACY_UNINSTALL_REG_SUBKEY);

    if legacy_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&legacy_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && fs::remove_file(&p).is_err() {
                    schedule_delete_on_reboot(&p);
                }
            }
        }
        if fs::remove_dir(&legacy_dir).is_err() {
            schedule_delete_on_reboot(&legacy_dir);
        }
    }
}

pub fn detect_conflicting_imes() -> Vec<String> {
    let mut found = Vec::new();
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return found;
    };
    let _snap_guard = HandleGuard(snap);

    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    if unsafe { Process32FirstW(snap, &mut entry) }.is_err() {
        return found;
    }
    loop {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let exe_name = String::from_utf16_lossy(&entry.szExeFile[..len]);
        if CONFLICTING_IME_EXES
            .iter()
            .any(|t| exe_name.eq_ignore_ascii_case(t))
            && !found.iter().any(|x: &String| x.eq_ignore_ascii_case(&exe_name))
        {
            found.push(exe_name);
        }
        if unsafe { Process32NextW(snap, &mut entry) }.is_err() {
            break;
        }
    }
    found.sort();
    found
}

pub fn stop_conflicting_imes() {
    terminate_matching_processes(CONFLICTING_IME_EXES);
}

fn run_hidden(exe: &Path, args: &[&str]) -> Result<(), String> {
    let output = Command::new(exe)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
        .map_err(|e| format!("Không chạy được {}: {e}", exe.display()))?;

    if output.status.success() {
        Ok(())
    } else {
        let code = output
            .status
            .code()
            .map_or_else(|| "unknown".to_string(), |c| c.to_string());
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        Err(format!(
            "{} thoát với mã {code}{}",
            exe.display(),
            if detail.is_empty() {
                String::new()
            } else {
                format!(": {detail}")
            }
        ))
    }
}

fn reg_key_exists(root: HKEY, subkey: &str) -> bool {
    let subkey_w = to_wide_nul(subkey);
    let mut hkey = HKEY::default();
    let status = unsafe { RegOpenKeyExW(root, PCWSTR(subkey_w.as_ptr()), 0, KEY_READ, &mut hkey) };
    if status == ERROR_SUCCESS {
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        true
    } else {
        false
    }
}

fn reg_set_sz(root: HKEY, subkey: &str, name: Option<&str>, val: &str) -> Result<(), String> {
    let subkey_w = to_wide_nul(subkey);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            root,
            PCWSTR(subkey_w.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("RegCreateKeyExW({subkey}) lỗi {}", status.0));
    }

    let name_w = name.map(to_wide_nul);
    let name_ptr = name_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    let val_w = to_wide_nul(val);
    let bytes =
        unsafe { std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * 2) };
    let set_status = unsafe { RegSetValueExW(hkey, name_ptr, 0, REG_SZ, Some(bytes)) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if set_status != ERROR_SUCCESS {
        return Err(format!("RegSetValueExW({subkey}) lỗi {}", set_status.0));
    }
    Ok(())
}

fn reg_set_dword(root: HKEY, subkey: &str, name: &str, val: u32) -> Result<(), String> {
    let subkey_w = to_wide_nul(subkey);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            root,
            PCWSTR(subkey_w.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("RegCreateKeyExW({subkey}) lỗi {}", status.0));
    }

    let name_w = to_wide_nul(name);
    let bytes = val.to_le_bytes();
    let set_status =
        unsafe { RegSetValueExW(hkey, PCWSTR(name_w.as_ptr()), 0, REG_DWORD, Some(&bytes)) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if set_status != ERROR_SUCCESS {
        return Err(format!("RegSetValueExW({subkey}\\{name}) lỗi {}", set_status.0));
    }
    Ok(())
}

fn reg_delete_value(root: HKEY, subkey: &str, name: &str) {
    let subkey_w = to_wide_nul(subkey);
    let mut hkey = HKEY::default();
    if unsafe { RegOpenKeyExW(root, PCWSTR(subkey_w.as_ptr()), 0, KEY_WRITE, &mut hkey) }
        == ERROR_SUCCESS
    {
        let name_w = to_wide_nul(name);
        unsafe {
            let _ = RegDeleteValueW(hkey, PCWSTR(name_w.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
}

fn reg_delete_tree(root: HKEY, subkey: &str) {
    let subkey_w = to_wide_nul(subkey);
    unsafe {
        let _ = RegDeleteTreeW(root, PCWSTR(subkey_w.as_ptr()));
    }
}

pub fn install(stop_conflicts: bool, launch_after: bool) -> Result<String, String> {
    if !PAYLOADS_READY || VIET_TSF_DLL.is_empty() || VIET_TRAY_EXE.is_empty() {
        return Err(
            "Bộ cài chưa nhúng đủ payload release (viet_tsf.dll / viet-tray.exe).".to_string(),
        );
    }

    if stop_conflicts {
        stop_conflicting_imes();
    }
    stop_tray_process();
    cleanup_legacy_vietrustime();

    let dir = install_dir();
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Không tạo được thư mục cài đặt {}: {e}", dir.display()))?;

    let dll_name = tsf_dll_filename();
    let dll_dst = dir.join(&dll_name);
    let tray_dst = dir.join("vnkr-tray.exe");
    let ico_dst = dir.join("logo.ico");
    let uninst_dst = dir.join("VNKR-Uninstall.exe");

    let mut has_locked_old_dll = false;
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            if let Some(fname) = p.file_name().and_then(|n| n.to_str()) {
                let lower = fname.to_ascii_lowercase();
                if (lower.starts_with("vnkr_tsf") || lower.starts_with("viet_tsf"))
                    && lower.contains(".dll")
                    && fname != dll_name
                    && fs::remove_file(&p).is_err()
                {
                    schedule_delete_on_reboot(&p);
                    has_locked_old_dll = true;
                }
            }
        }
    }

    let mut rotated = false;
    rotated |= write_file_replace_if_locked(&dll_dst, VIET_TSF_DLL)?;
    rotated |= write_file_replace_if_locked(&tray_dst, VIET_TRAY_EXE)?;
    let _ = write_file_replace_if_locked(&ico_dst, LOGO_ICO)?;

    if let Ok(cur_exe) = std::env::current_exe() {
        if cur_exe != uninst_dst {
            if let Ok(bytes) = fs::read(&cur_exe) {
                let _ = write_file_replace_if_locked(&uninst_dst, &bytes);
            }
        }
    }

    let dir_str = dir.to_string_lossy().to_string();
    let dll_str = dll_dst.to_string_lossy().to_string();
    let tray_str = tray_dst.to_string_lossy().to_string();
    let ico_str = ico_dst.to_string_lossy().to_string();
    let uninst_str = uninst_dst.to_string_lossy().to_string();

    // Grant AppContainer / Edge / Terminal / UWP Read & Execute rights cleanly.
    run_hidden(
        &system32_exe("icacls.exe"),
        &[&dir_str, "/grant", "*S-1-15-2-1:(OI)(CI)(RX)", "/T"],
    )?;

    run_hidden(&system32_exe("regsvr32.exe"), &["/s", &dll_str])?;

    let clsid_inproc = format!(r"SOFTWARE\Classes\CLSID\{CLSID_STR}\InProcServer32");
    if !reg_key_exists(HKEY_LOCAL_MACHINE, &clsid_inproc) {
        return Err(format!(
            "Đăng ký COM thất bại: không thấy key HKLM\\{clsid_inproc}"
        ));
    }

    // Ensure US QWERTY substitute layout (00000409) & enable VNKR TIP profile for current user.
    ensure_vnkr_tip_installed();
    let tip_profile_key = format!(
        r"SOFTWARE\Microsoft\CTF\TIP\{CLSID_STR}\LanguageProfile\0x0000042a\{PROFILE_GUID_STR}"
    );
    let _ = reg_set_dword(HKEY_LOCAL_MACHINE, &tip_profile_key, "SubstituteLayout", 0x0000_0409);

    // Add/Remove Programs metadata (Settings -> Apps).
    reg_set_sz(HKEY_LOCAL_MACHINE, UNINSTALL_REG_SUBKEY, Some("DisplayName"), APP_NAME)?;
    reg_set_sz(
        HKEY_LOCAL_MACHINE,
        UNINSTALL_REG_SUBKEY,
        Some("DisplayVersion"),
        APP_VERSION,
    )?;
    reg_set_sz(
        HKEY_LOCAL_MACHINE,
        UNINSTALL_REG_SUBKEY,
        Some("DisplayIcon"),
        &ico_str,
    )?;
    reg_set_sz(
        HKEY_LOCAL_MACHINE,
        UNINSTALL_REG_SUBKEY,
        Some("InstallLocation"),
        &dir_str,
    )?;
    reg_set_sz(
        HKEY_LOCAL_MACHINE,
        UNINSTALL_REG_SUBKEY,
        Some("UninstallString"),
        &format!("\"{uninst_str}\" --uninstall"),
    )?;
    reg_set_sz(
        HKEY_LOCAL_MACHINE,
        UNINSTALL_REG_SUBKEY,
        Some("QuietUninstallString"),
        &format!("\"{uninst_str}\" --uninstall --silent"),
    )?;
    reg_set_dword(HKEY_LOCAL_MACHINE, UNINSTALL_REG_SUBKEY, "NoModify", 1)?;
    reg_set_dword(HKEY_LOCAL_MACHINE, UNINSTALL_REG_SUBKEY, "NoRepair", 1)?;
    reg_set_dword(
        HKEY_LOCAL_MACHINE,
        UNINSTALL_REG_SUBKEY,
        "EstimatedSize",
        estimated_size_kb(),
    )?;

    // Khởi động cùng Windows mặc định; người dùng có thể tắt trong phần Mở rộng của Cài đặt.
    reg_set_sz(
        HKEY_CURRENT_USER,
        RUN_REG_SUBKEY,
        Some(APP_NAME),
        &format!("\"{tray_str}\""),
    )?;

    if launch_after {
        let explorer = windows_root().join("explorer.exe");
        let launched = Command::new(&explorer).arg(&tray_dst).spawn().is_ok();
        if !launched {
            let _ = Command::new(&tray_dst).spawn();
        }
    }

    if rotated || has_locked_old_dll {
        Ok(format!(
            "Đã cài {APP_NAME} {APP_VERSION} ({dll_name}) tại {dir_str}.\nCác app mở MỚI sẽ dùng bản mới ngay; các app đang mở sẵn từ trước giữ DLL cũ trong RAM đến khi mở lại app hoặc Sign-out/Restart.\nDùng Win + Space chọn VNKR, Ctrl + Shift để chuyển Anh/Việt."
        ))
    } else {
        Ok(format!(
            "Cài đặt {APP_NAME} {APP_VERSION} thành công tại {dir_str}.\nDùng Win + Space chọn VNKR (hoặc Ctrl + Shift để chuyển nhanh Anh/Việt)."
        ))
    }
}

pub fn uninstall() -> Result<String, String> {
    stop_tray_process();
    cleanup_legacy_vietrustime();

    let dir = install_dir();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            if let Some(fname) = p.file_name().and_then(|n| n.to_str()) {
                let lower = fname.to_ascii_lowercase();
                if lower.starts_with("vnkr_tsf") && lower.ends_with(".dll") {
                    let dll_str = p.to_string_lossy().to_string();
                    let _ = run_hidden(&system32_exe("regsvr32.exe"), &["/u", "/s", &dll_str]);
                }
            }
        }
    }

    reg_delete_value(HKEY_CURRENT_USER, RUN_REG_SUBKEY, APP_NAME);
    uninstall_vnkr_tip();
    reg_delete_tree(
        HKEY_LOCAL_MACHINE,
        &format!(r"SOFTWARE\Classes\CLSID\{CLSID_STR}"),
    );
    reg_delete_tree(
        HKEY_LOCAL_MACHINE,
        &format!(r"SOFTWARE\Microsoft\CTF\TIP\{CLSID_STR}"),
    );
    reg_delete_tree(HKEY_LOCAL_MACHINE, UNINSTALL_REG_SUBKEY);

    let mut deferred = false;
    if dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    if fs::remove_dir_all(&p).is_err() {
                        schedule_delete_on_reboot(&p);
                        deferred = true;
                    }
                } else if fs::remove_file(&p).is_err() {
                    schedule_delete_on_reboot(&p);
                    deferred = true;
                }
            }
        }
        if fs::remove_dir(&dir).is_err() {
            schedule_delete_on_reboot(&dir);
            deferred = true;
        }
    }

    if deferred {
        Ok("Đã gỡ đăng ký VNKR. Một vài file đang được Windows/trình gỡ cài đặt giữ sẽ tự xóa sạch sau khi Sign-out/Restart.".to_string())
    } else {
        Ok("Đã gỡ cài đặt VNKR hoàn toàn.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_modes() {
        assert_eq!(parse_args::<[&str; 0], &str>([]), SetupMode::Gui);
        assert_eq!(parse_args(["--install", "--silent"]), SetupMode::InstallSilent);
        assert_eq!(parse_args(["/S"]), SetupMode::InstallSilent);
        assert_eq!(
            parse_args(["--uninstall"]),
            SetupMode::Uninstall { silent: false }
        );
        assert_eq!(
            parse_args(["/uninstall", "/S"]),
            SetupMode::Uninstall { silent: true }
        );
    }

    #[test]
    fn to_wide_nul_terminates_correctly() {
        let wide = to_wide_nul("Viet");
        assert_eq!(wide, vec![b'V' as u16, b'i' as u16, b'e' as u16, b't' as u16, 0]);
    }

    #[test]
    fn write_file_replace_if_locked_creates_and_overwrites_temp_file() {
        let dir = std::env::temp_dir().join("viet_setup_test_write");
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("sample.bin");

        let rotated1 = write_file_replace_if_locked(&file, b"first").expect("initial write");
        assert!(!rotated1);
        assert_eq!(fs::read(&file).expect("read first"), b"first");

        let rotated2 = write_file_replace_if_locked(&file, b"second").expect("overwrite");
        assert!(!rotated2);
        assert_eq!(fs::read(&file).expect("read second"), b"second");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tsf_dll_filename_matches_version() {
        assert_eq!(tsf_dll_filename(), "vnkr_tsf_1_9_1.dll");
    }
}
