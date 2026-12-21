//! Persistent Windows 11 TSF Text Input Processor (TIP) registration and activation helper.

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr, TF_IPPMF_ENABLEPROFILE,
    TF_IPPMF_FORPROCESS, TF_IPPMF_FORSESSION, TF_PROFILETYPE_INPUTPROCESSOR,
};

pub const CLSID_VNKR: GUID = GUID::from_u128(0xa4c8e210_6f3b_4b91_9d2e_5c1a8f40e601);
pub const PROFILE_VNKR: GUID = GUID::from_u128(0xa4c8e210_6f3b_4b91_9d2e_5c1a8f40e602);
pub const VNKR_CLSID_STR: &str = "{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}";
pub const VNKR_TIP_STR: &str =
    "042A:{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E601}{A4C8E210-6F3B-4B91-9D2E-5C1A8F40E602}";

const LANGID_VIETNAMESE: u16 = 0x042A;
const ILOT_UNINSTALL: u32 = 0x0000_0001;
const KEYBOARD_SUBSTITUTES_SUBKEY: &str = r"Keyboard Layout\Substitutes";
const CTF_ASSEMBLY_VI_SUBKEY: &str =
    r"Software\Microsoft\CTF\Assemblies\0x0000042a\{34745C63-B2F0-4784-8B67-5E12C8701A31}";

#[link(name = "input")]
extern "system" {
    fn InstallLayoutOrTip(psz: *const u16, dw_flags: u32) -> i32;
}

struct ComInitGuard;
impl Drop for ComInitGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn reg_set_sz(subkey: &str, name: &str, val: &str) {
    let subkey_w = to_wide_nul(subkey);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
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
        return;
    }
    let name_w = to_wide_nul(name);
    let val_w = to_wide_nul(val);
    let bytes =
        unsafe { std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * 2) };
    let _ = unsafe { RegSetValueExW(hkey, PCWSTR(name_w.as_ptr()), 0, REG_SZ, Some(bytes)) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
}

fn reg_value_exists(subkey: &str, name: &str) -> bool {
    let subkey_w = to_wide_nul(subkey);
    let mut hkey = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey_w.as_ptr()), 0, KEY_READ, &mut hkey) }
        != ERROR_SUCCESS
    {
        return false;
    }
    let name_w = to_wide_nul(name);
    let mut val_type = REG_VALUE_TYPE(0);
    let mut size: u32 = 0;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut val_type),
            None,
            Some(&mut size),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    status == ERROR_SUCCESS
}

fn reg_get_sz(subkey: &str, name: &str) -> Option<String> {
    let subkey_w = to_wide_nul(subkey);
    let mut hkey = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey_w.as_ptr()), 0, KEY_READ, &mut hkey) }
        != ERROR_SUCCESS
    {
        return None;
    }
    let name_w = to_wide_nul(name);
    let mut val_type = REG_VALUE_TYPE(0);
    let mut size: u32 = 0;
    let st = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut val_type),
            None,
            Some(&mut size),
        )
    };
    if st != ERROR_SUCCESS || val_type != REG_SZ || size < 2 {
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let st2 = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut val_type),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if st2 != ERROR_SUCCESS || size < 2 {
        return None;
    }
    let u16s: Vec<u16> = buf[..size as usize]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&c| c != 0)
        .collect();
    Some(String::from_utf16_lossy(&u16s))
}

/// Returns true only when VNKR is present in the Windows 11 `User Profile` language list
/// AND is the default Vietnamese assembly TIP.
pub fn is_vnkr_in_user_profile() -> bool {
    let in_profile = reg_value_exists(r"Control Panel\International\User Profile\vi", VNKR_TIP_STR)
        || reg_value_exists(
            r"Control Panel\International\User Profile\vi-VN",
            VNKR_TIP_STR,
        );
    let is_default_asm = reg_get_sz(CTF_ASSEMBLY_VI_SUBKEY, "Default")
        .is_some_and(|v| v.eq_ignore_ascii_case(VNKR_CLSID_STR));
    in_profile && is_default_asm
}

fn ensure_win_user_language_list() {
    let script = format!(
        "$tip = '{VNKR_TIP_STR}'; \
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
    let _ = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .creation_flags(CREATE_NO_WINDOW.0)
        .status();
}

/// Ensures US-QWERTY base substitute, persistent Windows 11 language profile registration,
/// `InstallLayoutOrTip`, and optional immediate TSF profile activation.
pub fn ensure_vnkr_profile_registered_and_active(activate_now: bool) {
    // Keep US QWERTY (00000409) as the base substitute so password fields never remap digits.
    reg_set_sz(KEYBOARD_SUBSTITUTES_SUBKEY, "0000042a", "00000409");
    reg_set_sz(KEYBOARD_SUBSTITUTES_SUBKEY, "0000042A", "00000409");

    if !is_vnkr_in_user_profile() {
        ensure_win_user_language_list();
    }

    let legacy_vi_w = to_wide_nul("042A:0000042A");
    let tip_w = to_wide_nul(VNKR_TIP_STR);
    unsafe {
        let _ = InstallLayoutOrTip(legacy_vi_w.as_ptr(), ILOT_UNINSTALL);
        let _ = InstallLayoutOrTip(tip_w.as_ptr(), 0);
    }

    if activate_now {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let _com_guard = if hr.is_ok() { Some(ComInitGuard) } else { None };
        let mgr: Result<ITfInputProcessorProfileMgr, _> =
            unsafe { CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) };
        if let Ok(profile_mgr) = mgr {
            let flags = TF_IPPMF_FORPROCESS | TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE;
            unsafe {
                let _ = profile_mgr.ActivateProfile(
                    TF_PROFILETYPE_INPUTPROCESSOR,
                    LANGID_VIETNAMESE,
                    &CLSID_VNKR,
                    &PROFILE_VNKR,
                    HKL(0x0000_0409usize as *mut _),
                    flags,
                );
            }
        }
    }
}
