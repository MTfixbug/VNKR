//! TSF display attribute provider so VNKR composing text renders cleanly with NO underline (`TF_LS_NONE`).

use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};

use windows::core::{implement, BSTR, Error, GUID, Result};
use windows::Win32::Foundation::{E_INVALIDARG, E_POINTER, FALSE, S_FALSE};
use windows::Win32::UI::TextServices::{
    IEnumTfDisplayAttributeInfo, IEnumTfDisplayAttributeInfo_Impl, ITfDisplayAttributeInfo,
    ITfDisplayAttributeInfo_Impl, TF_ATTR_INPUT, TF_CT_NONE, TF_DA_COLOR, TF_DISPLAYATTRIBUTE,
    TF_LS_NONE,
};

use crate::guids::GUID_DISPLAY_ATTR_VNKR;

#[implement(ITfDisplayAttributeInfo)]
pub struct VnkrDisplayAttributeInfo;

impl ITfDisplayAttributeInfo_Impl for VnkrDisplayAttributeInfo_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        Ok(GUID_DISPLAY_ATTR_VNKR)
    }

    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from("VNKR Composing (No Underline)"))
    }

    fn GetAttributeInfo(&self, pda: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            if pda.is_null() {
                return Err(Error::from_hresult(E_POINTER));
            }
            unsafe {
                *pda = TF_DISPLAYATTRIBUTE {
                    crText: TF_DA_COLOR {
                        r#type: TF_CT_NONE,
                        ..Default::default()
                    },
                    crBk: TF_DA_COLOR {
                        r#type: TF_CT_NONE,
                        ..Default::default()
                    },
                    lsStyle: TF_LS_NONE,
                    fBoldLine: FALSE,
                    crLine: TF_DA_COLOR {
                        r#type: TF_CT_NONE,
                        ..Default::default()
                    },
                    bAttr: TF_ATTR_INPUT,
                };
            }
            Ok(())
        }));
        res.unwrap_or(Err(Error::from_hresult(E_INVALIDARG)))
    }

    fn SetAttributeInfo(&self, _pda: *const TF_DISPLAYATTRIBUTE) -> Result<()> {
        Ok(())
    }

    fn Reset(&self) -> Result<()> {
        Ok(())
    }
}

#[implement(IEnumTfDisplayAttributeInfo)]
pub struct VnkrEnumDisplayAttributeInfo {
    done: Cell<bool>,
}

impl VnkrEnumDisplayAttributeInfo {
    pub fn new() -> Self {
        Self {
            done: Cell::new(false),
        }
    }
}

impl IEnumTfDisplayAttributeInfo_Impl for VnkrEnumDisplayAttributeInfo_Impl {
    fn Clone(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(VnkrEnumDisplayAttributeInfo {
            done: Cell::new(self.done.get()),
        }
        .into())
    }

    fn Next(
        &self,
        ulcount: u32,
        rginfo: *mut Option<ITfDisplayAttributeInfo>,
        pcfetched: *mut u32,
    ) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            if !pcfetched.is_null() {
                unsafe {
                    *pcfetched = 0;
                }
            }
            if ulcount == 0 {
                return Ok(());
            }
            if rginfo.is_null() {
                return Err(Error::from_hresult(E_POINTER));
            }
            if self.done.get() {
                return Err(Error::from_hresult(S_FALSE));
            }

            let info: ITfDisplayAttributeInfo = VnkrDisplayAttributeInfo.into();
            unsafe {
                *rginfo = Some(info);
                if !pcfetched.is_null() {
                    *pcfetched = 1;
                }
            }
            self.done.set(true);
            if ulcount > 1 {
                Err(Error::from_hresult(S_FALSE))
            } else {
                Ok(())
            }
        }));
        res.unwrap_or(Err(Error::from_hresult(E_INVALIDARG)))
    }

    fn Reset(&self) -> Result<()> {
        self.done.set(false);
        Ok(())
    }

    fn Skip(&self, ulcount: u32) -> Result<()> {
        if ulcount > 0 {
            self.done.set(true);
        }
        Ok(())
    }
}
