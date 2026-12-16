//! Native Windows 11 x64 TSF In-Process COM Server DLL (`vnkr_tsf.dll`).

mod context;
mod display_attr;
mod edit;
mod factory;
mod guids;
mod langbar;
mod register;
mod service;

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};

use windows::core::{Interface, GUID, HRESULT};
use windows::Win32::Foundation::{
    BOOL, CLASS_E_CLASSNOTAVAILABLE, E_FAIL, E_POINTER, HMODULE, S_FALSE, S_OK, TRUE,
};
use windows::Win32::System::Com::IClassFactory;
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

use crate::factory::VietClassFactory;
use crate::guids::CLSID_VIET_RUST_IME;

pub(crate) static DLL_REF_COUNT: AtomicUsize = AtomicUsize::new(0);
static DLL_HMODULE: AtomicUsize = AtomicUsize::new(0);

fn saturating_dec(counter: &AtomicUsize) {
    let _ = counter.try_update(Ordering::Relaxed, Ordering::Relaxed, |cur| {
        Some(cur.saturating_sub(1))
    });
}

pub(crate) fn inc_dll_ref() {
    DLL_REF_COUNT.fetch_add(1, Ordering::Relaxed);
}

pub(crate) fn dec_dll_ref() {
    saturating_dec(&DLL_REF_COUNT);
}

pub(crate) struct DllRefGuard;

impl DllRefGuard {
    pub(crate) fn new() -> Self {
        inc_dll_ref();
        Self
    }
}

impl Default for DllRefGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for DllRefGuard {
    fn drop(&mut self) {
        dec_dll_ref();
    }
}

#[no_mangle]
pub extern "system" fn DllMain(
    hinst_dll: HMODULE,
    fdw_reason: u32,
    _lpv_reserved: *mut c_void,
) -> BOOL {
    let res = catch_unwind(|| {
        if fdw_reason == DLL_PROCESS_ATTACH {
            DLL_HMODULE.store(hinst_dll.0 as usize, Ordering::Relaxed);
        }
        TRUE
    });
    res.unwrap_or(TRUE)
}

/// COM class object factory entry point.
///
/// # Safety
/// Caller must pass valid `rclsid`, `riid`, and `ppv` pointers.
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    let res = catch_unwind(AssertUnwindSafe(|| {
        if ppv.is_null() {
            return E_POINTER;
        }
        *ppv = std::ptr::null_mut();
        if rclsid.is_null() || riid.is_null() {
            return E_POINTER;
        }
        if *rclsid != CLSID_VIET_RUST_IME {
            return CLASS_E_CLASSNOTAVAILABLE;
        }

        let factory: IClassFactory = VietClassFactory::new().into();
        factory.query(riid, ppv)
    }));
    res.unwrap_or(E_FAIL)
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    catch_unwind(|| {
        if DLL_REF_COUNT.load(Ordering::Relaxed) == 0 {
            S_OK
        } else {
            S_FALSE
        }
    })
    .unwrap_or(E_FAIL)
}

#[no_mangle]
pub extern "system" fn DllRegisterServer() -> HRESULT {
    catch_unwind(|| {
        let raw_hmod = DLL_HMODULE.load(Ordering::Relaxed) as *mut c_void;
        let hmod = HMODULE(raw_hmod);
        match register::register_server(hmod) {
            Ok(()) => S_OK,
            Err(e) => e.code(),
        }
    })
    .unwrap_or(E_FAIL)
}

#[no_mangle]
pub extern "system" fn DllUnregisterServer() -> HRESULT {
    catch_unwind(|| match register::unregister_server() {
        Ok(()) => S_OK,
        Err(e) => e.code(),
    })
    .unwrap_or(E_FAIL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saturating_dec_never_underflows() {
        let counter = AtomicUsize::new(2);
        saturating_dec(&counter);
        assert_eq!(counter.load(Ordering::Relaxed), 1);
        saturating_dec(&counter);
        assert_eq!(counter.load(Ordering::Relaxed), 0);
        saturating_dec(&counter);
        assert_eq!(counter.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn dll_ref_guard_balances_inc_and_dec() {
        let before = DLL_REF_COUNT.load(Ordering::Relaxed);
        {
            let _guard = DllRefGuard::new();
            assert!(DLL_REF_COUNT.load(Ordering::Relaxed) > before);
        }
        assert_eq!(DLL_REF_COUNT.load(Ordering::Relaxed), before);
    }
}
