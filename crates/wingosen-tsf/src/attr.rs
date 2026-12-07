//! A display attribute with no underline. Apps draw a composition with their
//! own underline unless the input method gives one; Chromium honours
//! `TF_LS_NONE` and then draws the word like any other text.
use crate::guard;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{E_INVALIDARG, S_FALSE};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, GUID_PROP_ATTRIBUTE, IEnumTfDisplayAttributeInfo, IEnumTfDisplayAttributeInfo_Impl,
    ITfCategoryMgr, ITfContext, ITfDisplayAttributeInfo, ITfDisplayAttributeInfo_Impl, ITfRange, TF_ATTR_INPUT,
    TF_CT_NONE, TF_DISPLAYATTRIBUTE, TF_LS_NONE,
};
use windows_core::{BSTR, GUID, Result, implement};

thread_local! {
    static CURRENT: Cell<Option<u32>> = const { Cell::new(None) };
}

/// The atom to mark compositions with in this thread, if any.
pub fn current() -> Option<u32> {
    CURRENT.get()
}

pub fn set_current(atom: Option<u32>) {
    CURRENT.set(atom);
}

pub const GUID_ATTR_PLAIN: GUID = GUID::from_u128(0xf90f350e_1a0b_47e0_9ef2_aff49cd647ae);

/// The atom contexts store for the attribute, valid in this process.
pub fn atom() -> Option<u32> {
    let cats: ITfCategoryMgr = unsafe { CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) }.ok()?;
    unsafe { cats.RegisterGUID(&GUID_ATTR_PLAIN) }.ok()
}

/// Marks `range` with the attribute.
pub fn apply(ctx: &ITfContext, ec: u32, range: &ITfRange, atom: u32) -> Result<()> {
    let prop = unsafe { ctx.GetProperty(&GUID_ATTR_PROP)? };
    let mut v = VARIANT::default();
    unsafe {
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = VT_I4;
        inner.Anonymous.lVal = atom as i32;
        prop.SetValue(ec, range, &v)
    }
}

const GUID_ATTR_PROP: GUID = GUID_PROP_ATTRIBUTE;

pub fn info(guid: &GUID) -> Result<ITfDisplayAttributeInfo> {
    if *guid == GUID_ATTR_PLAIN { Ok(PlainInfo.into()) } else { Err(E_INVALIDARG.into()) }
}

pub fn infos() -> IEnumTfDisplayAttributeInfo {
    PlainEnum { done: AtomicBool::new(false) }.into()
}

#[implement(ITfDisplayAttributeInfo)]
struct PlainInfo;

impl ITfDisplayAttributeInfo_Impl for PlainInfo_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        guard("GetGUID", || Ok(GUID_ATTR_PLAIN))
    }

    fn GetDescription(&self) -> Result<BSTR> {
        guard("GetDescription", || Ok(BSTR::from("wingosen word being typed")))
    }

    fn GetAttributeInfo(&self, pda: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        guard("GetAttributeInfo", || {
            if pda.is_null() {
                return Err(E_INVALIDARG.into());
            }
            let mut da = TF_DISPLAYATTRIBUTE::default();
            da.crText.r#type = TF_CT_NONE;
            da.crBk.r#type = TF_CT_NONE;
            da.lsStyle = TF_LS_NONE;
            da.fBoldLine = false.into();
            da.crLine.r#type = TF_CT_NONE;
            da.bAttr = TF_ATTR_INPUT;
            unsafe { *pda = da };
            Ok(())
        })
    }

    fn SetAttributeInfo(&self, _pda: *const TF_DISPLAYATTRIBUTE) -> Result<()> {
        guard("SetAttributeInfo", || Ok(()))
    }

    fn Reset(&self) -> Result<()> {
        guard("Reset", || Ok(()))
    }
}

#[implement(IEnumTfDisplayAttributeInfo)]
struct PlainEnum {
    done: AtomicBool,
}

impl IEnumTfDisplayAttributeInfo_Impl for PlainEnum_Impl {
    fn Clone(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        guard("Clone", || Ok(PlainEnum { done: AtomicBool::new(self.done.load(Ordering::Relaxed)) }.into()))
    }

    fn Next(&self, count: u32, out: *mut Option<ITfDisplayAttributeInfo>, fetched: *mut u32) -> Result<()> {
        guard("Next", || {
            let n = if count > 0 && !out.is_null() && !self.done.swap(true, Ordering::Relaxed) {
                unsafe { out.write(Some(PlainInfo.into())) };
                1
            } else {
                0
            };
            if !fetched.is_null() {
                unsafe { *fetched = n };
            }
            if n == count { Ok(()) } else { Err(S_FALSE.into()) }
        })
    }

    fn Reset(&self) -> Result<()> {
        guard("Reset", || {
            self.done.store(false, Ordering::Relaxed);
            Ok(())
        })
    }

    fn Skip(&self, count: u32) -> Result<()> {
        guard("Skip", || {
            if count > 0 {
                self.done.store(true, Ordering::Relaxed);
            }
            Ok(())
        })
    }
}
