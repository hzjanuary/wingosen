//! Switching the keyboard for the whole session, as Win+Space does. The
//! profile manager is made for each switch and let go after: switches are
//! rare, and keeping it would keep the text framework's code in memory.

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, CLSID_TF_ThreadMgr, ITfInputProcessorProfileMgr, ITfThreadMgr, TF_INPUTPROCESSORPROFILE,
    TF_IPP_FLAG_ENABLED, TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE, TF_IPPMF_FORSESSION, TF_PROFILETYPE_INPUTPROCESSOR,
    TF_PROFILETYPE_KEYBOARDLAYOUT,
};
use windows_core::{GUID, Result};

use crate::state::LANG_VI;

const CLSID_NGOSEN: GUID = GUID::from_u128(0xFEF335C1_45C7_4881_BD3F_EFF4DE739B68);
const PROFILE_NGOSEN: GUID = GUID::from_u128(0x4C471A3C_972C_4DA5_AB01_CC2F39195DF6);
const LANG_EN_US: u16 = 0x0409;
const FLAGS: u32 = TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE;

fn manager() -> Result<ITfInputProcessorProfileMgr> {
    unsafe { CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) }
}

/// Rung for the apps to read their settings again. Must match wingosen-tsf's
/// SETTINGS_COMPARTMENT and settings/Tsf.cs.
const SETTINGS_COMPARTMENT: GUID = GUID::from_u128(0xE4C81F5D_FCD7_439D_B220_AE29997EAE1E);

/// Has every app using Ngo Sen read its settings again, as the settings window
/// does after a save.
pub fn tell_apps() -> Result<()> {
    unsafe {
        let tm: ITfThreadMgr = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)?;
        let client = tm.Activate()?;
        let rung = (|| {
            let bell = tm.GetGlobalCompartment()?.GetCompartment(&SETTINGS_COMPARTMENT)?;
            let last = bell.GetValue().ok().and_then(|v| i32::try_from(&v).ok()).unwrap_or(0);
            bell.SetValue(client, &VARIANT::from(last.wrapping_add(1)))
        })();
        tm.Deactivate()?;
        rung
    }
}

/// Switches to Ngo Sen (measured to work from a background process on
/// Windows 10, 2026-12-14).
pub fn activate_ngosen() -> Result<()> {
    unsafe {
        manager()?.ActivateProfile(
            TF_PROFILETYPE_INPUTPROCESSOR,
            LANG_VI,
            &CLSID_NGOSEN,
            &PROFILE_NGOSEN,
            HKL::default(),
            FLAGS,
        )
    }
}

/// Switches to the user's first keyboard in another language, US English
/// first: the one Ctrl+Shift would reach. Gives its layout, for the caller
/// to ask the app as well; None when there is none. `layout` is taken before
/// those when it is in the list, then any keyboard of its language, another
/// Vietnamese one included: Windows tells no other program which
/// one an app uses, so with several the first is taken.
pub fn activate_other(layout: Option<u32>) -> Result<Option<HKL>> {
    let mgr = manager()?;
    let profiles = unsafe { mgr.EnumProfiles(0)? };
    let mut best: Option<TF_INPUTPROCESSORPROFILE> = None;
    loop {
        let mut p = [TF_INPUTPROCESSORPROFILE::default()];
        let mut got = 0u32;
        if unsafe { profiles.Next(&mut p, &mut got) }.is_err() || got == 0 {
            break;
        }
        let p = p[0];
        let wanted = |p: &TF_INPUTPROCESSORPROFILE| {
            p.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT && layout.is_some_and(|l| p.hkl.0 as usize as u32 == l)
        };
        let same_language = |p: &TF_INPUTPROCESSORPROFILE| layout.is_some_and(|l| l as u16 == p.langid);
        if p.dwFlags & TF_IPP_FLAG_ENABLED == 0 || p.clsid == CLSID_NGOSEN || (p.langid == LANG_VI && !same_language(&p)) {
            continue;
        }
        let rank = |p: &TF_INPUTPROCESSORPROFILE| (wanted(p), same_language(p), p.langid == LANG_EN_US);
        if best.as_ref().is_none_or(|b| rank(&p) > rank(b)) {
            best = Some(p);
        }
    }
    let Some(p) = best else { return Ok(None) };
    unsafe { mgr.ActivateProfile(p.dwProfileType, p.langid, &p.clsid, &p.guidProfile, p.hkl, FLAGS)? };
    Ok(Some(p.hkl))
}
