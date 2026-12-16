//! COM `IClassFactory` implementation for `VietTextService`.

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};

use windows::core::{implement, Error, IUnknown, Interface, Result, GUID};
use windows::Win32::Foundation::{BOOL, CLASS_E_NOAGGREGATION, E_POINTER};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::UI::TextServices::ITfTextInputProcessorEx;

use crate::service::VietTextService;
use crate::{dec_dll_ref, inc_dll_ref};

#[implement(IClassFactory)]
pub struct VietClassFactory;

impl VietClassFactory {
    pub fn new() -> Self {
        inc_dll_ref();
        Self
    }
}

impl Drop for VietClassFactory {
    fn drop(&mut self) {
        dec_dll_ref();
    }
}

impl IClassFactory_Impl for VietClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Option<&IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            if ppvobject.is_null() || riid.is_null() {
                return Err(Error::from_hresult(E_POINTER));
            }
            unsafe {
                *ppvobject = std::ptr::null_mut();
            }
            if punkouter.is_some() {
                return Err(Error::from_hresult(CLASS_E_NOAGGREGATION));
            }

            let tip: ITfTextInputProcessorEx = VietTextService::new().into();
            let unk: IUnknown = tip.cast()?;
            let hr = unsafe { unk.query(riid, ppvobject) };
            hr.ok()
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Err(Error::from_hresult(windows::Win32::Foundation::E_FAIL)),
        }
    }

    fn LockServer(&self, flock: BOOL) -> Result<()> {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if flock.as_bool() {
                inc_dll_ref();
            } else {
                dec_dll_ref();
            }
        }));
        Ok(())
    }
}
