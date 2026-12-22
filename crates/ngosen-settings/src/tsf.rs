//! Tells every running copy of the input method to read its settings again: a global TSF compartment
//! is shared by all processes, elevated and sandboxed ones included.

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::TextServices::{CLSID_TF_ThreadMgr, ITfThreadMgr};
use windows_core::{GUID, Result};

/// Must match SETTINGS_COMPARTMENT in crates/wingosen-tsf/src/service.rs.
const SETTINGS: GUID = GUID::from_u128(0xe4c81f5d_fcd7_439d_b220_ae29997eae1e);

/// False when TSF could not be reached: the setting is saved all the same, and apps read it when they
/// next start.
pub fn settings_changed() -> bool {
    notify().is_ok()
}

fn notify() -> Result<()> {
    unsafe {
        let tm: ITfThreadMgr = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)?;
        let client = tm.Activate()?;
        let told = (|| {
            let value = tm.GetGlobalCompartment()?.GetCompartment(&SETTINGS)?;
            // Any new value wakes the listeners; a counter keeps it new.
            let old = value.GetValue().ok().and_then(|v| i32::try_from(&v).ok()).unwrap_or(0);
            value.SetValue(client, &VARIANT::from(old.wrapping_add(1)))
        })();
        let _ = tm.Deactivate();
        told
    }
}
