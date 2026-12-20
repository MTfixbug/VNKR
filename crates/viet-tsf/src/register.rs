//! COM InProcServer32 & Windows 11 TSF profile/category registration.

use std::path::PathBuf;

use windows::core::{Interface, GUID, PCWSTR};
use windows::Win32::Foundation::{BOOL, ERROR_SUCCESS, HMODULE};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE,
    KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, ITfCategoryMgr,
    ITfInputProcessorProfileMgr, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER, GUID_TFCAT_TIPCAP_COMLESS,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT, GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT,
    GUID_TFCAT_TIPCAP_SECUREMODE, GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED, GUID_TFCAT_TIP_KEYBOARD, TF_IPPMF_ENABLEPROFILE,
    TF_IPPMF_FORPROCESS, TF_IPPMF_FORSESSION, TF_PROFILETYPE_INPUTPROCESSOR,
};

use crate::guids::{
    format_guid_braced, CLSID_VIET_RUST_IME, GUID_PROFILE_VIET_RUST_IME, IME_DISPLAY_NAME,
    LANGID_VIETNAMESE,
};

const ILOT_UNINSTALL: u32 = 0x0000_0001;
const US_QWERTY_KLID: usize = 0x0000_0409;

#[link(name = "input")]
extern "system" {
    fn InstallLayoutOrTip(psz: *const u16, dw_flags: u32) -> i32;
}

fn tip_profile_string() -> String {
    let clsid_str = format_guid_braced(&CLSID_VIET_RUST_IME);
    let profile_str = format_guid_braced(&GUID_PROFILE_VIET_RUST_IME);
    format!("042A:{clsid_str}{profile_str}")
}

fn reg_set_dword(subkey: &str, value_name: &str, data: u32) -> windows::core::Result<()> {
    let subkey_w = to_wide_nul(subkey);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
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
        return Err(windows::core::Error::from_hresult(status.to_hresult()));
    }
    let name_w = to_wide_nul(value_name);
    let bytes = data.to_le_bytes();
    let set_status = unsafe { RegSetValueExW(hkey, PCWSTR(name_w.as_ptr()), 0, REG_DWORD, Some(&bytes)) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if set_status != ERROR_SUCCESS {
        return Err(windows::core::Error::from_hresult(set_status.to_hresult()));
    }
    Ok(())
}

const TSF_CATEGORIES: &[GUID] = &[
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_SECUREMODE,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT,
    GUID_TFCAT_TIPCAP_COMLESS,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
];

fn to_wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn to_wide_slice(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn module_path(hmodule: HMODULE) -> windows::core::Result<PathBuf> {
    let mut cap = 1024usize;
    loop {
        let mut buf = vec![0u16; cap];
        let len = unsafe { GetModuleFileNameW(hmodule, &mut buf) } as usize;
        if len == 0 {
            return Err(windows::core::Error::from_win32());
        }
        if len < buf.len() || cap >= 32_768 {
            let s = String::from_utf16_lossy(&buf[..len]);
            return Ok(PathBuf::from(s));
        }
        cap *= 2;
    }
}

fn reg_set_sz(subkey: &str, value_name: Option<&str>, data: &str) -> windows::core::Result<()> {
    let subkey_w = to_wide_nul(subkey);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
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
        return Err(windows::core::Error::from_hresult(status.to_hresult()));
    }

    let name_w = value_name.map(to_wide_nul);
    let name_ptr = name_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    let data_w = to_wide_nul(data);
    let byte_slice = unsafe {
        std::slice::from_raw_parts(data_w.as_ptr() as *const u8, data_w.len() * 2)
    };
    let set_status = unsafe { RegSetValueExW(hkey, name_ptr, 0, REG_SZ, Some(byte_slice)) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if set_status != ERROR_SUCCESS {
        return Err(windows::core::Error::from_hresult(set_status.to_hresult()));
    }
    Ok(())
}

struct ComInitGuard(bool);
impl Drop for ComInitGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn init_com_for_reg() -> ComInitGuard {
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    ComInitGuard(hr.is_ok())
}

pub fn register_server(hmodule: HMODULE) -> windows::core::Result<()> {
    if let Err(e) = register_server_inner(hmodule) {
        let _ = unregister_server();
        return Err(e);
    }
    Ok(())
}

fn register_server_inner(hmodule: HMODULE) -> windows::core::Result<()> {
    let dll_path = module_path(hmodule)?;
    let dll_str = dll_path.to_string_lossy().to_string();
    let clsid_str = format_guid_braced(&CLSID_VIET_RUST_IME);

    let clsid_key = format!("SOFTWARE\\Classes\\CLSID\\{clsid_str}");
    let inproc_key = format!("{clsid_key}\\InProcServer32");

    reg_set_sz(&clsid_key, None, IME_DISPLAY_NAME)?;
    reg_set_sz(&inproc_key, None, &dll_str)?;
    reg_set_sz(&inproc_key, Some("ThreadingModel"), "Apartment")?;

    let _com = init_com_for_reg();

    let icon_path = dll_path
        .parent()
        .map(|p| p.join("logo.ico"))
        .filter(|p| p.exists())
        .unwrap_or_else(|| dll_path.clone());
    let icon_str = icon_path.to_string_lossy().to_string();

    let desc_w = to_wide_slice(IME_DISPLAY_NAME);
    let icon_w = to_wide_slice(&icon_str);

    let profile_mgr: ITfInputProcessorProfileMgr =
        unsafe { CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)? };

    // Bind standard US QWERTY KLID (`0x00000409`, verified existing under Control\Keyboard Layouts)
    // so Windows NEVER falls back to legacy `0x0000042A` (kbdvntc.dll number-row diacritics) in password fields.
    let us_qwerty_hkl = HKL(US_QWERTY_KLID as *mut core::ffi::c_void);
    unsafe {
        profile_mgr.RegisterProfile(
            &CLSID_VIET_RUST_IME,
            LANGID_VIETNAMESE,
            &GUID_PROFILE_VIET_RUST_IME,
            &desc_w,
            &icon_w,
            0,
            us_qwerty_hkl,
            0,
            BOOL(1),
            0,
        )?;
    }

    // Explicitly stamp SubstituteLayout = 0x00000409 in the TIP profile key as belt-and-suspenders.
    let profile_str = format_guid_braced(&GUID_PROFILE_VIET_RUST_IME);
    let profile_key = format!(
        "SOFTWARE\\Microsoft\\CTF\\TIP\\{clsid_str}\\LanguageProfile\\0x0000042a\\{profile_str}"
    );
    let _ = reg_set_dword(&profile_key, "SubstituteLayout", US_QWERTY_KLID as u32);

    let cat_mgr: ITfCategoryMgr =
        unsafe { CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)? };

    for cat in TSF_CATEGORIES {
        unsafe {
            cat_mgr.RegisterCategory(&CLSID_VIET_RUST_IME, cat, &CLSID_VIET_RUST_IME)?;
        }
    }

    // Enable and activate the profile for the registering session using US QWERTY base layout.
    let tip_w = to_wide_nul(&tip_profile_string());
    unsafe {
        let _ = InstallLayoutOrTip(tip_w.as_ptr(), 0);
        let _ = profile_mgr.ActivateProfile(
            TF_PROFILETYPE_INPUTPROCESSOR,
            LANGID_VIETNAMESE,
            &CLSID_VIET_RUST_IME,
            &GUID_PROFILE_VIET_RUST_IME,
            us_qwerty_hkl,
            TF_IPPMF_FORPROCESS | TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE,
        );
    }

    Ok(())
}

pub fn unregister_server() -> windows::core::Result<()> {
    let _com = init_com_for_reg();

    let tip_w = to_wide_nul(&tip_profile_string());
    unsafe {
        let _ = InstallLayoutOrTip(tip_w.as_ptr(), ILOT_UNINSTALL);
    }

    if let Ok(cat_mgr) =
        unsafe { CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) }
    {
        for cat in TSF_CATEGORIES {
            unsafe {
                let _ = cat_mgr.UnregisterCategory(&CLSID_VIET_RUST_IME, cat, &CLSID_VIET_RUST_IME);
            }
        }
    }

    if let Ok(profile_mgr) = unsafe {
        CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        )
    } {
        unsafe {
            let _ = profile_mgr.UnregisterProfile(
                &CLSID_VIET_RUST_IME,
                LANGID_VIETNAMESE,
                &GUID_PROFILE_VIET_RUST_IME,
                0,
            );
        }
    }

    let clsid_str = format_guid_braced(&CLSID_VIET_RUST_IME);
    let clsid_key = format!("SOFTWARE\\Classes\\CLSID\\{clsid_str}");
    let clsid_key_w = to_wide_nul(&clsid_key);
    let _ = unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(clsid_key_w.as_ptr())) };

    // Suppress unused Interface warning if any
    let _ = core::mem::size_of::<ITfInputProcessorProfileMgr>();
    let _ = <ITfCategoryMgr as Interface>::IID;

    Ok(())
}
