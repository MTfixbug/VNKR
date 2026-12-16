//! Balanced Windows 11 TSF Language Bar / Taskbar input-mode indicator (`V` / `E`).

use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use windows::core::{implement, BSTR, Error, GUID, Interface, IUnknown, PCWSTR, Result};
use windows::Win32::Foundation::{
    BOOL, COLORREF, E_INVALIDARG, E_NOINTERFACE, E_POINTER, OLE_E_NOCONNECTION, POINT, RECT,
};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    DrawTextW, SelectObject, SetBkColor, SetBkMode, SetTextColor, ANTIALIASED_QUALITY,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FW_BOLD, HBITMAP,
    OPAQUE, OUT_DEFAULT_PRECIS,
};
use windows::Win32::UI::TextServices::{
    ITfLangBarItem, ITfLangBarItemButton, ITfLangBarItemButton_Impl, ITfLangBarItemSink,
    ITfLangBarItem_Impl, ITfMenu, ITfSource, ITfSource_Impl, TfLBIClick, GUID_LBI_INPUTMODE,
    TF_LANGBARITEMINFO, TF_LBI_ICON, TF_LBI_STYLE_BTN_BUTTON, TF_LBI_STYLE_SHOWNINTRAY,
    TF_LBI_TOOLTIP,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

use crate::guids::{CLSID_VIET_RUST_IME, GUID_LANGBAR_VNKR_MODE};

pub struct LangBarHandle {
    mode_vi: Cell<bool>,
    sink: RefCell<Option<ITfLangBarItemSink>>,
}

impl LangBarHandle {
    pub fn new(mode_vi: bool) -> Rc<Self> {
        Rc::new(Self {
            mode_vi: Cell::new(mode_vi),
            sink: RefCell::new(None),
        })
    }

    pub fn set_mode_vi(&self, is_vi: bool) {
        if self.mode_vi.replace(is_vi) != is_vi {
            let sink_opt = self.sink.borrow().clone();
            if let Some(sink) = sink_opt {
                unsafe {
                    let _ = sink.OnUpdate(TF_LBI_ICON | TF_LBI_TOOLTIP);
                }
            }
        }
    }
}

#[implement(ITfLangBarItem, ITfLangBarItemButton, ITfSource)]
pub struct VnkrLangBarButton {
    handle: Rc<LangBarHandle>,
}

impl VnkrLangBarButton {
    pub fn new(handle: Rc<LangBarHandle>) -> Self {
        Self { handle }
    }
}

impl ITfLangBarItem_Impl for VnkrLangBarButton_Impl {
    fn GetInfo(&self, pinfo: *mut TF_LANGBARITEMINFO) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            if pinfo.is_null() {
                return Err(Error::from_hresult(E_POINTER));
            }
            let mut info = TF_LANGBARITEMINFO {
                clsidService: CLSID_VIET_RUST_IME,
                guidItem: GUID_LANGBAR_VNKR_MODE,
                dwStyle: TF_LBI_STYLE_BTN_BUTTON | TF_LBI_STYLE_SHOWNINTRAY,
                ulSort: 0,
                szDescription: [0u16; 32],
            };
            for (i, u) in "VNKR".encode_utf16().take(31).enumerate() {
                info.szDescription[i] = u;
            }
            unsafe {
                *pinfo = info;
            }
            Ok(())
        }));
        res.unwrap_or(Err(Error::from_hresult(E_INVALIDARG)))
    }

    fn GetStatus(&self) -> Result<u32> {
        Ok(0)
    }

    fn Show(&self, _fshow: BOOL) -> Result<()> {
        Ok(())
    }

    fn GetTooltipString(&self) -> Result<BSTR> {
        let s = if self.handle.mode_vi.get() {
            "VNKR — Tiếng Việt (Telex)"
        } else {
            "VNKR — English"
        };
        Ok(BSTR::from(s))
    }
}

impl ITfLangBarItemButton_Impl for VnkrLangBarButton_Impl {
    fn OnClick(&self, _click: TfLBIClick, _pt: &POINT, _prcarea: *const RECT) -> Result<()> {
        Ok(())
    }

    fn InitMenu(&self, _pmenu: Option<&ITfMenu>) -> Result<()> {
        Ok(())
    }

    fn OnMenuSelect(&self, _wid: u32) -> Result<()> {
        Ok(())
    }

    fn GetIcon(&self) -> Result<HICON> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<HICON> {
            create_balanced_badge_icon(self.handle.mode_vi.get())
                .ok_or_else(|| Error::from_hresult(windows::Win32::Foundation::E_FAIL))
        }));
        res.unwrap_or_else(|_| Err(Error::from_hresult(windows::Win32::Foundation::E_FAIL)))
    }

    fn GetText(&self) -> Result<BSTR> {
        Ok(BSTR::from(if self.handle.mode_vi.get() { "V" } else { "E" }))
    }
}

impl ITfSource_Impl for VnkrLangBarButton_Impl {
    fn AdviseSink(&self, riid: *const GUID, punk: Option<&IUnknown>) -> Result<u32> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<u32> {
            if riid.is_null() {
                return Err(Error::from_hresult(E_INVALIDARG));
            }
            let target = unsafe { *riid };
            if target != ITfLangBarItemSink::IID {
                return Err(Error::from_hresult(E_NOINTERFACE));
            }
            let Some(unk) = punk else {
                return Err(Error::from_hresult(E_INVALIDARG));
            };
            let sink: ITfLangBarItemSink = unk.cast()?;
            *self.handle.sink.borrow_mut() = Some(sink);
            Ok(1)
        }));
        res.unwrap_or_else(|_| Err(Error::from_hresult(E_INVALIDARG)))
    }

    fn UnadviseSink(&self, dwcookie: u32) -> Result<()> {
        if dwcookie != 1 {
            return Err(Error::from_hresult(OLE_E_NOCONNECTION));
        }
        *self.handle.sink.borrow_mut() = None;
        Ok(())
    }
}

#[allow(dead_code)]
pub fn langbar_input_mode_guid() -> GUID {
    GUID_LBI_INPUTMODE
}

/// Render a crisp, symmetrically centered `32×32` rounded-square taskbar icon (`V` or `E`).
fn create_balanced_badge_icon(mode_vi: bool) -> Option<HICON> {
    const SIZE: i32 = 32;
    let (bg_r, bg_g, bg_b): (u8, u8, u8) = if mode_vi {
        (0xC8, 0x4B, 0x31) // #C84B31 warm rust
    } else {
        (0x33, 0x41, 0x55) // #334155 slate gray
    };
    let letter = if mode_vi { "V" } else { "E" };

    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut glyph_bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let glyph_bmp = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut glyph_bits, None, 0).ok()?;
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() || glyph_bits.is_null() {
            let _ = DeleteObject(glyph_bmp);
            if !hdc.is_invalid() {
                let _ = DeleteDC(hdc);
            }
            return None;
        }

        let old_bmp = SelectObject(hdc, glyph_bmp);
        std::ptr::write_bytes(glyph_bits as *mut u32, 0, (SIZE * SIZE) as usize);

        let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
        let font = CreateFontW(
            -21,
            0,
            0,
            0,
            FW_BOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            ANTIALIASED_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            PCWSTR(face.as_ptr()),
        );
        let old_font = SelectObject(hdc, font);
        let _ = SetBkMode(hdc, OPAQUE);
        let _ = SetBkColor(hdc, COLORREF(0x0000_0000));
        let _ = SetTextColor(hdc, COLORREF(0x00FF_FFFF));
        let mut rc = RECT {
            left: 0,
            top: -1,
            right: SIZE,
            bottom: SIZE - 1,
        };
        let mut txt: Vec<u16> = letter.encode_utf16().collect();
        let _ = DrawTextW(hdc, &mut txt, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(hdc, old_font);
        let _ = DeleteObject(font);
        SelectObject(hdc, old_bmp);
        let _ = DeleteDC(hdc);

        let mut out_bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let out_bmp = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut out_bits, None, 0).ok()?;
        if out_bits.is_null() {
            let _ = DeleteObject(glyph_bmp);
            let _ = DeleteObject(out_bmp);
            return None;
        }

        let src = std::slice::from_raw_parts(glyph_bits as *const u32, (SIZE * SIZE) as usize);
        let dst = std::slice::from_raw_parts_mut(out_bits as *mut u32, (SIZE * SIZE) as usize);

        // Rounded-square SDF (margin 2px -> 28×28 box centered in 32×32, corner radius 6.0)
        let half = 13.5f32;
        let radius = 5.5f32;
        for y in 0..SIZE {
            for x in 0..SIZE {
                let idx = (y * SIZE + x) as usize;
                let px = (x as f32) + 0.5 - 16.0;
                let py = (y as f32) + 0.5 - 16.0;
                let qx = px.abs() - (half - radius);
                let qy = py.abs() - (half - radius);
                let outside = qx.max(0.0).hypot(qy.max(0.0));
                let inside = qx.max(qy).min(0.0);
                let dist = outside + inside - radius;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    dst[idx] = 0;
                    continue;
                }
                let g_cov = (((src[idx] >> 8) & 0xFF) as f32) / 255.0;
                let r = (bg_r as f32 + (255.0 - bg_r as f32) * g_cov).round() as u32;
                let g = (bg_g as f32 + (255.0 - bg_g as f32) * g_cov).round() as u32;
                let b = (bg_b as f32 + (255.0 - bg_b as f32) * g_cov).round() as u32;
                let a = (cov * 255.0).round() as u32;
                // Premultiplied BGRA for 32-bit Windows HICON
                let pr = (r * a + 127) / 255;
                let pg = (g * a + 127) / 255;
                let pb = (b * a + 127) / 255;
                dst[idx] = (a << 24) | (pr << 16) | (pg << 8) | pb;
            }
        }

        let mask_bmp: HBITMAP = CreateBitmap(SIZE, SIZE, 1, 1, None);
        let ii = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: out_bmp,
        };
        let hicon = CreateIconIndirect(&ii).ok();
        let _ = DeleteObject(mask_bmp);
        let _ = DeleteObject(out_bmp);
        let _ = DeleteObject(glyph_bmp);
        hicon
    }
}
