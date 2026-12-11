//! wingosen text service: a TSF keyboard TIP that edits Vietnamese words in
//! place, without an underlined composition, wherever the app allows it.
#![cfg(windows)]
#![allow(non_snake_case)]

mod attr;
mod clickwatch;
mod config;
mod edit;
mod imm;
mod langbar;
mod register;
mod repost;
mod service;
mod sta;
mod table;

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicPtr, Ordering};

use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_POINTER, E_UNEXPECTED, HINSTANCE, S_FALSE,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_core::{BOOL, GUID, HRESULT, IUnknown, Interface, Ref, Result, implement};

/// COM class id of the text service.
pub const CLSID_WINGOSEN: GUID = GUID::from_u128(0xfef335c1_45c7_4881_bd3f_eff4de739b68);
/// TSF language profile id (Vietnamese).
pub const PROFILE_WINGOSEN: GUID = GUID::from_u128(0x4c471a3c_972c_4da5_ab01_cc2f39195df6);
pub const LANGID_VIETNAMESE: u16 = 0x042A;

static MODULE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

pub(crate) fn module() -> HINSTANCE {
    HINSTANCE(MODULE.load(Ordering::Relaxed))
}

/// Runs `f` and turns a panic into an error: this code runs inside other
/// people's processes and must never unwind into them.
pub(crate) fn guard<T>(what: &str, f: impl FnOnce() -> Result<T>) -> Result<T> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(_) => {
            config::log(&format!("panic in {what}"));
            Err(E_UNEXPECTED.into())
        }
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(hinst: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        MODULE.store(hinst.0, Ordering::Relaxed);
    }
    true.into()
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        guard("CreateInstance", || {
            if object.is_null() {
                return Err(E_POINTER.into());
            }
            unsafe { *object = std::ptr::null_mut() };
            if outer.is_some() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            let unknown: IUnknown = service::TextService::new().into();
            unsafe { unknown.query(iid, object).ok() }
        })
    }

    fn LockServer(&self, _lock: BOOL) -> Result<()> {
        Ok(())
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllGetClassObject(
    clsid: *const GUID,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    let r = guard("DllGetClassObject", || {
        if out.is_null() || clsid.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *out = std::ptr::null_mut() };
        if unsafe { *clsid } != CLSID_WINGOSEN {
            return Err(CLASS_E_CLASSNOTAVAILABLE.into());
        }
        let factory: IClassFactory = Factory.into();
        unsafe { factory.query(iid, out).ok() }
    });
    r.map(|()| HRESULT(0)).unwrap_or_else(|e| e.code())
}

/// The DLL stays loaded once a text service is created; TSF keeps TIPs
/// for the life of the thread anyway.
#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

#[unsafe(no_mangle)]
extern "system" fn DllRegisterServer() -> HRESULT {
    to_hresult(guard("DllRegisterServer", register::register))
}

#[unsafe(no_mangle)]
extern "system" fn DllUnregisterServer() -> HRESULT {
    to_hresult(guard("DllUnregisterServer", register::unregister))
}

/// Called by the settings window, which loads this DLL for it: forgets what
/// Đoán dấu learned and the chat abbreviations kept as typed. 0 when done,
/// 1 when something was not forgotten (the log says what), 2 on a panic.
/// It waits for the files' lock: the window calls it off its UI thread.
#[unsafe(no_mangle)]
extern "system" fn NgoSenForgetLearned() -> i32 {
    match catch_unwind(config::forget_learned) {
        Ok(Ok(())) => {
            config::log("learned: forgotten from the settings window");
            0
        }
        Ok(Err(e)) => {
            config::log(&format!("learned: not forgotten: {e}"));
            1
        }
        Err(_) => {
            config::log("panic in NgoSenForgetLearned");
            2
        }
    }
}

fn to_hresult(r: Result<()>) -> HRESULT {
    match r {
        Ok(()) => HRESULT(0),
        Err(e) => e.code(),
    }
}
