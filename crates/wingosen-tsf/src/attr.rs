//! Display attributes for the word being typed: one with no underline, and
//! one with a solid underline for "Gạch chân". Apps draw a composition with
//! their own underline unless the input method gives one, and some (WPF)
//! draw none at all; Chromium honours `TF_LS_NONE` and then draws the word
//! like any other text.
use crate::guard;
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{E_INVALIDARG, S_FALSE};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, GUID_PROP_ATTRIBUTE, IEnumTfDisplayAttributeInfo, IEnumTfDisplayAttributeInfo_Impl,
    ITfCategoryMgr, ITfContext, ITfDisplayAttributeInfo, ITfDisplayAttributeInfo_Impl, ITfRange, TF_ATTR_INPUT,
    TF_CT_NONE, TF_DISPLAYATTRIBUTE, TF_LS_NONE, TF_LS_SOLID,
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
pub const GUID_ATTR_UNDERLINE: GUID = GUID::from_u128(0x5d0e8c41_7b2f_4a6e_9c13_2f8a1d6b4e90);
const ALL: [GUID; 2] = [GUID_ATTR_PLAIN, GUID_ATTR_UNDERLINE];

/// The atom contexts store for the plain attribute, valid in this process.
pub fn atom() -> Option<u32> {
    register(&GUID_ATTR_PLAIN)
}

/// The atom for the underlined attribute.
pub fn underline_atom() -> Option<u32> {
    register(&GUID_ATTR_UNDERLINE)
}

fn register(guid: &GUID) -> Option<u32> {
    let cats: ITfCategoryMgr = unsafe { CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) }.ok()?;
    unsafe { cats.RegisterGUID(guid) }.ok()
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
    if ALL.contains(guid) { Ok(Info { guid: *guid }.into()) } else { Err(E_INVALIDARG.into()) }
}

pub fn infos() -> IEnumTfDisplayAttributeInfo {
    InfoEnum { next: AtomicU32::new(0) }.into()
}

#[implement(ITfDisplayAttributeInfo)]
struct Info {
    guid: GUID,
}

impl ITfDisplayAttributeInfo_Impl for Info_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        guard("GetGUID", || Ok(self.guid))
    }

    fn GetDescription(&self) -> Result<BSTR> {
        guard("GetDescription", || Ok(BSTR::from("Ngó Sen word being typed")))
    }

    fn GetAttributeInfo(&self, pda: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        guard("GetAttributeInfo", || {
            if pda.is_null() {
                return Err(E_INVALIDARG.into());
            }
            let mut da = TF_DISPLAYATTRIBUTE::default();
            da.crText.r#type = TF_CT_NONE;
            da.crBk.r#type = TF_CT_NONE;
            da.lsStyle = if self.guid == GUID_ATTR_UNDERLINE { TF_LS_SOLID } else { TF_LS_NONE };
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
struct InfoEnum {
    next: AtomicU32,
}

impl IEnumTfDisplayAttributeInfo_Impl for InfoEnum_Impl {
    fn Clone(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        guard("Clone", || Ok(InfoEnum { next: AtomicU32::new(self.next.load(Ordering::Relaxed)) }.into()))
    }

    fn Next(&self, count: u32, out: *mut Option<ITfDisplayAttributeInfo>, fetched: *mut u32) -> Result<()> {
        guard("Next", || {
            let mut n = 0;
            while n < count && !out.is_null() {
                let at = self.next.load(Ordering::Relaxed) as usize;
                let Some(guid) = ALL.get(at) else { break };
                unsafe { out.add(n as usize).write(Some(Info { guid: *guid }.into())) };
                self.next.store(at as u32 + 1, Ordering::Relaxed);
                n += 1;
            }
            if !fetched.is_null() {
                unsafe { *fetched = n };
            }
            if n == count { Ok(()) } else { Err(S_FALSE.into()) }
        })
    }

    fn Reset(&self) -> Result<()> {
        guard("Reset", || {
            self.next.store(0, Ordering::Relaxed);
            Ok(())
        })
    }

    fn Skip(&self, count: u32) -> Result<()> {
        guard("Skip", || {
            let at = self.next.load(Ordering::Relaxed).saturating_add(count).min(ALL.len() as u32);
            self.next.store(at, Ordering::Relaxed);
            Ok(())
        })
    }
}
