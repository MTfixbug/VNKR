//! Windows startup (`HKCU\...\Run\VNKR`) management.

use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "VNKR";
const LEGACY_VALUE_NAME: &str = "VietRustIME";

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn current_exe_quoted() -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let len = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
    if len == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buf[..len]);
    Some(format!("\"{path}\""))
}

pub fn sync_auto_start(enabled: bool) {
    let subkey_w = to_wide_nul(RUN_SUBKEY);
    let name_w = to_wide_nul(VALUE_NAME);
    let legacy_w = to_wide_nul(LEGACY_VALUE_NAME);

    if enabled {
        let Some(cmd) = current_exe_quoted() else {
            return;
        };
        let mut hkey = HKEY::default();
        let st = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut hkey,
                None,
            )
        };
        if st == ERROR_SUCCESS {
            let cmd_w = to_wide_nul(&cmd);
            let bytes = unsafe {
                std::slice::from_raw_parts(cmd_w.as_ptr() as *const u8, cmd_w.len() * 2)
            };
            unsafe {
                let _ = RegDeleteValueW(hkey, PCWSTR(legacy_w.as_ptr()));
                let _ = RegSetValueExW(hkey, PCWSTR(name_w.as_ptr()), 0, REG_SZ, Some(bytes));
                let _ = RegCloseKey(hkey);
            }
        }
    } else {
        let mut hkey = HKEY::default();
        let st = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            )
        };
        if st == ERROR_SUCCESS {
            unsafe {
                let _ = RegDeleteValueW(hkey, PCWSTR(legacy_w.as_ptr()));
                let _ = RegDeleteValueW(hkey, PCWSTR(name_w.as_ptr()));
                let _ = RegCloseKey(hkey);
            }
        }
    }
}
