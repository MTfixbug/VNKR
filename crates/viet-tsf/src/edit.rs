//! TSF `ITfEditSession` implementations for updating, committing, undoing, ending,
//! and caret-recomposing compositions without underlines (`GUID_PROP_ATTRIBUTE`).

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

use windows::core::{implement, Interface, Result, VARIANT};
use windows::Win32::UI::TextServices::{
    ITfComposition, ITfCompositionSink, ITfContext, ITfContextComposition, ITfEditSession,
    ITfEditSession_Impl, ITfInsertAtSelection, ITfRange, GUID_PROP_ATTRIBUTE,
    INSERT_TEXT_AT_SELECTION_FLAGS, TF_AE_NONE, TF_ANCHOR_END, TF_DEFAULT_SELECTION,
    TF_IAS_QUERYONLY, TF_SELECTION, TF_SELECTIONSTYLE,
};

fn set_caret_at_end(context: &ITfContext, ec: u32, range: &ITfRange) -> Result<()> {
    let caret_range = unsafe { range.Clone()? };
    unsafe { caret_range.Collapse(ec, TF_ANCHOR_END)? };
    let mut sel = [TF_SELECTION {
        range: ManuallyDrop::new(Some(caret_range)),
        style: TF_SELECTIONSTYLE {
            ase: TF_AE_NONE,
            fInterimChar: false.into(),
        },
    }];
    let res = unsafe { context.SetSelection(ec, &sel) };
    let _ = unsafe { ManuallyDrop::take(&mut sel[0].range) };
    res
}

fn apply_display_attr(context: &ITfContext, ec: u32, range: &ITfRange, atom: u32) {
    if atom == 0 {
        return;
    }
    if let Ok(prop) = unsafe { context.GetProperty(&GUID_PROP_ATTRIBUTE) } {
        let val = VARIANT::from(atom as i32);
        unsafe {
            let _ = prop.SetValue(ec, range, &val);
        }
    }
}

fn acquire_selection_range(context: &ITfContext, ec: u32) -> Result<ITfRange> {
    if let Ok(insert) = context.cast::<ITfInsertAtSelection>() {
        if let Ok(range) = unsafe { insert.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[]) } {
            return Ok(range);
        }
    }

    let mut sel = [TF_SELECTION::default()];
    let mut fetched = 0u32;
    unsafe { context.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched)? };
    let range_opt = unsafe { ManuallyDrop::take(&mut sel[0].range) };
    range_opt.ok_or_else(|| windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))
}

#[implement(ITfEditSession)]
pub struct UpdateCompositionSession {
    pub context: ITfContext,
    pub comp_slot: Rc<RefCell<Option<ITfComposition>>>,
    pub comp_sink: ITfCompositionSink,
    pub text_utf16: Vec<u16>,
    pub display_attr_atom: u32,
    pub(crate) _dll_ref: crate::DllRefGuard,
}

impl ITfEditSession_Impl for UpdateCompositionSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            let existing = { self.comp_slot.borrow().clone() };
            if let Some(comp) = existing {
                let range = unsafe { comp.GetRange()? };
                unsafe { range.SetText(ec, 0, &self.text_utf16)? };
                if self.text_utf16.is_empty() {
                    set_caret_at_end(&self.context, ec, &range)?;
                    *self.comp_slot.borrow_mut() = None;
                    unsafe {
                        let _ = comp.EndComposition(ec);
                    }
                } else {
                    apply_display_attr(&self.context, ec, &range, self.display_attr_atom);
                    set_caret_at_end(&self.context, ec, &range)?;
                }
                return Ok(());
            }

            if self.text_utf16.is_empty() {
                return Ok(());
            }

            let range = acquire_selection_range(&self.context, ec)?;
            let ctx_comp: ITfContextComposition = self.context.cast()?;
            let comp = unsafe { ctx_comp.StartComposition(ec, &range, &self.comp_sink)? };
            unsafe { range.SetText(ec, 0, &self.text_utf16)? };
            apply_display_attr(&self.context, ec, &range, self.display_attr_atom);
            set_caret_at_end(&self.context, ec, &range)?;
            *self.comp_slot.borrow_mut() = Some(comp);
            Ok(())
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Ok(()),
        }
    }
}

#[implement(ITfEditSession)]
pub struct PeekWordBeforeCaretSession {
    pub context: ITfContext,
    pub result: Rc<RefCell<Option<(String, usize)>>>,
    pub(crate) _dll_ref: crate::DllRefGuard,
}

impl ITfEditSession_Impl for PeekWordBeforeCaretSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            let mut sel = [TF_SELECTION::default()];
            let mut fetched = 0u32;
            unsafe { self.context.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched)? };
            let range_opt = unsafe { ManuallyDrop::take(&mut sel[0].range) };
            let Some(range) = range_opt else {
                return Ok(());
            };
            if fetched == 0 || !unsafe { range.IsEmpty(ec)? }.as_bool() {
                return Ok(());
            }

            let peek_range = unsafe { range.Clone()? };
            let mut shifted = 0i32;
            unsafe { peek_range.ShiftStart(ec, -16, &mut shifted, std::ptr::null())? };
            if shifted >= 0 {
                return Ok(());
            }

            let mut buf = [0u16; 32];
            let mut cch = 0u32;
            unsafe { peek_range.GetText(ec, 0, &mut buf, &mut cch)? };
            let slice = &buf[..(cch as usize).min(buf.len())];
            let Ok(text) = String::from_utf16(slice) else {
                return Ok(());
            };

            let chars: Vec<char> = text.chars().collect();
            let word_start = chars
                .iter()
                .rposition(|c| !c.is_alphabetic())
                .map_or(0, |pos| pos + 1);
            if word_start >= chars.len() {
                return Ok(());
            }

            // Do not recompose suffixes attached to digits or structural IT/code separators (`_`, `.`, `/`, etc.).
            if word_start > 0 {
                let prev = chars[word_start - 1];
                let clean_boundary = prev.is_whitespace()
                    || matches!(prev, '(' | '[' | '{' | '"' | '\'' | ',' | ';' | '!' | '?');
                if !clean_boundary {
                    return Ok(());
                }
            }

            let word: String = chars[word_start..].iter().collect();
            let char_len = chars.len() - word_start;
            if (1..=12).contains(&char_len) {
                let utf16_len = word.encode_utf16().count();
                *self.result.borrow_mut() = Some((word, utf16_len));
            }
            Ok(())
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Ok(()),
        }
    }
}

#[implement(ITfEditSession)]
pub struct RecomposeBeforeCaretSession {
    pub context: ITfContext,
    pub comp_slot: Rc<RefCell<Option<ITfComposition>>>,
    pub comp_sink: ITfCompositionSink,
    pub replace_len_utf16: usize,
    pub text_utf16: Vec<u16>,
    pub display_attr_atom: u32,
    pub(crate) _dll_ref: crate::DllRefGuard,
}

impl ITfEditSession_Impl for RecomposeBeforeCaretSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            if let Some(old_comp) = self.comp_slot.borrow_mut().take() {
                unsafe {
                    let _ = old_comp.EndComposition(ec);
                }
            }

            let mut sel = [TF_SELECTION::default()];
            let mut fetched = 0u32;
            unsafe { self.context.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched)? };
            let range_opt = unsafe { ManuallyDrop::take(&mut sel[0].range) };
            let Some(range) = range_opt else {
                return Ok(());
            };
            if fetched == 0 || !unsafe { range.IsEmpty(ec)? }.as_bool() {
                return Ok(());
            }

            let mut shifted = 0i32;
            unsafe {
                range.ShiftStart(
                    ec,
                    -(self.replace_len_utf16 as i32),
                    &mut shifted,
                    std::ptr::null(),
                )?;
            }
            if shifted >= 0 || (-shifted) as usize != self.replace_len_utf16 {
                return Ok(());
            }

            let ctx_comp: ITfContextComposition = self.context.cast()?;
            let comp = unsafe { ctx_comp.StartComposition(ec, &range, &self.comp_sink)? };
            unsafe { range.SetText(ec, 0, &self.text_utf16)? };
            apply_display_attr(&self.context, ec, &range, self.display_attr_atom);
            set_caret_at_end(&self.context, ec, &range)?;
            *self.comp_slot.borrow_mut() = Some(comp);
            Ok(())
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Ok(()),
        }
    }
}

#[implement(ITfEditSession)]
pub struct CommitCompositionSession {
    pub context: ITfContext,
    pub comp_slot: Rc<RefCell<Option<ITfComposition>>>,
    pub text_utf16: Vec<u16>,
    pub(crate) _dll_ref: crate::DllRefGuard,
}

impl ITfEditSession_Impl for CommitCompositionSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            let existing = { self.comp_slot.borrow_mut().take() };
            if let Some(comp) = existing {
                let range = unsafe { comp.GetRange()? };
                let mut same_text = false;
                if self.text_utf16.len() <= 64 {
                    let mut buf = [0u16; 64];
                    let mut cch = 0u32;
                    if unsafe { range.GetText(ec, 0, &mut buf, &mut cch) }.is_ok() {
                        let len = cch as usize;
                        if len <= buf.len() && &buf[..len] == self.text_utf16.as_slice() {
                            same_text = true;
                        }
                    }
                }
                if !same_text {
                    unsafe { range.SetText(ec, 0, &self.text_utf16)? };
                    set_caret_at_end(&self.context, ec, &range)?;
                }
                unsafe { comp.EndComposition(ec)? };
                return Ok(());
            }

            if !self.text_utf16.is_empty() {
                if let Ok(insert) = self.context.cast::<ITfInsertAtSelection>() {
                    let range = unsafe {
                        insert.InsertTextAtSelection(
                            ec,
                            INSERT_TEXT_AT_SELECTION_FLAGS(0),
                            &self.text_utf16,
                        )?
                    };
                    set_caret_at_end(&self.context, ec, &range)?;
                }
            }
            Ok(())
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Ok(()),
        }
    }
}

#[implement(ITfEditSession)]
pub struct UndoLastSession {
    pub context: ITfContext,
    pub comp_slot: Rc<RefCell<Option<ITfComposition>>>,
    pub replace_len_utf16: usize,
    pub replacement_utf16: Vec<u16>,
    pub(crate) _dll_ref: crate::DllRefGuard,
}

impl ITfEditSession_Impl for UndoLastSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            let existing = self.comp_slot.borrow_mut().take();
            if let Some(comp) = existing {
                unsafe {
                    let _ = comp.EndComposition(ec);
                }
            }

            let mut sel = [TF_SELECTION::default()];
            let mut fetched = 0u32;
            unsafe { self.context.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched)? };
            let range_opt = unsafe { ManuallyDrop::take(&mut sel[0].range) };
            let Some(range) = range_opt else {
                return Ok(());
            };
            if fetched == 0 {
                return Ok(());
            }

            let shift = -(self.replace_len_utf16 as i32);
            let mut actual = 0i32;
            unsafe {
                range.Collapse(ec, TF_ANCHOR_END)?;
                range.ShiftStart(ec, shift, &mut actual, std::ptr::null())?;
                range.SetText(ec, 0, &self.replacement_utf16)?;
            }
            set_caret_at_end(&self.context, ec, &range)?;
            Ok(())
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Ok(()),
        }
    }
}

#[implement(ITfEditSession)]
pub struct EndCompositionSession {
    pub comp_slot: Rc<RefCell<Option<ITfComposition>>>,
    pub(crate) _dll_ref: crate::DllRefGuard,
}

impl ITfEditSession_Impl for EndCompositionSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            let existing = self.comp_slot.borrow_mut().take();
            if let Some(comp) = existing {
                unsafe {
                    let _ = comp.EndComposition(ec);
                }
            }
            Ok(())
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Ok(()),
        }
    }
}

#[implement(ITfEditSession)]
pub struct HasNonEmptySelectionSession {
    pub context: ITfContext,
    pub has_selection: Rc<RefCell<bool>>,
    pub(crate) _dll_ref: crate::DllRefGuard,
}

impl ITfEditSession_Impl for HasNonEmptySelectionSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            let mut sel = [TF_SELECTION::default()];
            let mut fetched = 0u32;
            unsafe { self.context.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched)? };
            let range_opt = unsafe { ManuallyDrop::take(&mut sel[0].range) };
            if fetched > 0 {
                if let Some(range) = range_opt {
                    if !unsafe { range.IsEmpty(ec)? }.as_bool() {
                        *self.has_selection.borrow_mut() = true;
                    }
                }
            }
            Ok(())
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Ok(()),
        }
    }
}

/// Extract up to 2 preceding words `(prev2, prev1)` immediately before the caret for TSF Lookback (Mốc 2.2).
pub fn extract_last_two_words(text: &str) -> (Option<String>, Option<String>) {
    let trimmed = text.trim_end();
    if trimmed.is_empty() {
        return (None, None);
    }
    let mut words: Vec<String> = Vec::new();
    for raw_tok in trimmed.split_whitespace().rev() {
        let tok = raw_tok.trim_matches(|c: char| !c.is_alphabetic());
        if !tok.is_empty() && tok.chars().all(|c| c.is_alphabetic()) {
            words.push(tok.to_string());
            if words.len() == 2 {
                break;
            }
        } else {
            break;
        }
    }
    match words.len() {
        0 => (None, None),
        1 => (None, Some(words.remove(0))),
        _ => {
            let p1 = words.remove(0);
            let p2 = words.remove(0);
            (Some(p2), Some(p1))
        }
    }
}

pub type PrecedingWordsSlot = Rc<RefCell<Option<(Option<String>, Option<String>)>>>;

#[implement(ITfEditSession)]
pub struct PeekContextBeforeCaretSession {
    pub context: ITfContext,
    pub result: PrecedingWordsSlot,
    pub(crate) _dll_ref: crate::DllRefGuard,
}

impl ITfEditSession_Impl for PeekContextBeforeCaretSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            let mut sel = [TF_SELECTION::default()];
            let mut fetched = 0u32;
            unsafe { self.context.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched)? };
            let range_opt = unsafe { ManuallyDrop::take(&mut sel[0].range) };
            let Some(range) = range_opt else {
                return Ok(());
            };
            if fetched == 0 || !unsafe { range.IsEmpty(ec)? }.as_bool() {
                return Ok(());
            }

            let peek_range = unsafe { range.Clone()? };
            let mut shifted = 0i32;
            unsafe { peek_range.ShiftStart(ec, -48, &mut shifted, std::ptr::null())? };
            if shifted >= 0 {
                return Ok(());
            }

            let mut buf = [0u16; 96];
            let mut cch = 0u32;
            unsafe { peek_range.GetText(ec, 0, &mut buf, &mut cch)? };
            let slice = &buf[..(cch as usize).min(buf.len())];
            if let Ok(text) = String::from_utf16(slice) {
                if !text.trim().is_empty() {
                    *self.result.borrow_mut() = Some(extract_last_two_words(&text));
                }
            }
            Ok(())
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Ok(()),
        }
    }
}

/// Direct TSF selection read session for Selection Proofread (Mốc 3.2).
#[implement(ITfEditSession)]
pub struct GetSelectedTextSession {
    pub context: ITfContext,
    pub result: Rc<RefCell<Option<String>>>,
    pub(crate) _dll_ref: crate::DllRefGuard,
}

impl ITfEditSession_Impl for GetSelectedTextSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            let mut sel = [TF_SELECTION::default()];
            let mut fetched = 0u32;
            unsafe { self.context.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched)? };
            let range_opt = unsafe { ManuallyDrop::take(&mut sel[0].range) };
            let Some(range) = range_opt else {
                return Ok(());
            };
            if fetched == 0 || unsafe { range.IsEmpty(ec)? }.as_bool() {
                return Ok(());
            }
            let mut out = Vec::<u16>::new();
            let mut buf = [0u16; 512];
            let cur = unsafe { range.Clone()? };
            loop {
                let mut cch = 0u32;
                if unsafe { cur.GetText(ec, 0, &mut buf, &mut cch) }.is_err() || cch == 0 {
                    break;
                }
                let n = (cch as usize).min(buf.len());
                out.extend_from_slice(&buf[..n]);
                if out.len() >= 16_384 {
                    break;
                }
                let mut shifted = 0i32;
                if unsafe { cur.ShiftStart(ec, n as i32, &mut shifted, std::ptr::null()) }.is_err()
                    || shifted <= 0
                {
                    break;
                }
            }
            if !out.is_empty() {
                if let Ok(s) = String::from_utf16(&out) {
                    if !s.is_empty() {
                        *self.result.borrow_mut() = Some(s);
                    }
                }
            }
            Ok(())
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Ok(()),
        }
    }
}

/// Direct TSF selection replace session for Selection Proofread (Mốc 3.2).
#[implement(ITfEditSession)]
pub struct ReplaceSelectedTextSession {
    pub context: ITfContext,
    pub replacement_utf16: Vec<u16>,
    pub applied: Rc<RefCell<bool>>,
    pub(crate) _dll_ref: crate::DllRefGuard,
}

impl ITfEditSession_Impl for ReplaceSelectedTextSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let res = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
            let mut sel = [TF_SELECTION::default()];
            let mut fetched = 0u32;
            unsafe { self.context.GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut fetched)? };
            let range_opt = unsafe { ManuallyDrop::take(&mut sel[0].range) };
            let Some(range) = range_opt else {
                return Ok(());
            };
            if fetched == 0 || unsafe { range.IsEmpty(ec)? }.as_bool() {
                return Ok(());
            }
            unsafe { range.SetText(ec, 0, &self.replacement_utf16)? };
            set_caret_at_end(&self.context, ec, &range)?;
            *self.applied.borrow_mut() = true;
            Ok(())
        }));
        match res {
            Ok(inner) => inner,
            Err(_) => Ok(()),
        }
    }
}
