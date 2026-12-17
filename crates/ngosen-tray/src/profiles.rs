//! Switching the keyboard for the whole session, as Win+Space does. The
//! profile manager is made for each switch and let go after: switches are
//! rare, and keeping it would keep the text framework's code in memory.

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr, TF_INPUTPROCESSORPROFILE,
    TF_IPP_FLAG_ENABLED, TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE, TF_IPPMF_FORSESSION, TF_PROFILETYPE_INPUTPROCESSOR,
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
/// to ask the app as well; None when there is none.
pub fn activate_other() -> Result<Option<HKL>> {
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
        if p.dwFlags & TF_IPP_FLAG_ENABLED == 0 || p.langid == LANG_VI {
            continue;
        }
        let better = match &best {
            None => true,
            Some(b) => b.langid != LANG_EN_US && p.langid == LANG_EN_US,
        };
        if better {
            best = Some(p);
        }
    }
    let Some(p) = best else { return Ok(None) };
    unsafe { mgr.ActivateProfile(p.dwProfileType, p.langid, &p.clsid, &p.guidProfile, p.hkl, FLAGS)? };
    Ok(Some(p.hkl))
}
