//! COM and TSF registration, run by `regsvr32` from an elevated installer.

use windows::Win32::Foundation::{E_ACCESSDENIED, ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{ACTIVATE_KEYBOARD_LAYOUT_FLAGS, HKL, KLF_NOTELLSHELL, KLF_SUBSTITUTE_OK, LoadKeyboardLayoutW};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT, GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT, ITfCategoryMgr,
    ITfInputProcessorProfileMgr, ITfInputProcessorProfiles,
};
use windows_core::{GUID, HSTRING, PCWSTR, Result};

use crate::{CLSID_WINGOSEN, LANGID_VIETNAMESE, PROFILE_WINGOSEN, module};

// The name users see; wingosen is only the repository name.
const DESCRIPTION: &str = "Ngó Sen";

/// US English keyboard layout (KLID 00000409).
const US_LAYOUT: HKL = HKL(0x0409_0409 as *mut core::ffi::c_void);

const CATEGORIES: [GUID; 4] = [
    GUID_TFCAT_TIP_KEYBOARD,
    // Lets apps ask for the look of the word being typed (no underline).
    GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    // Store apps, the Start menu search box and the lock screen.
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
];

fn clsid_key() -> String {
    format!("CLSID\\{{{:?}}}", CLSID_WINGOSEN)
}

fn dll_path() -> Vec<u16> {
    let mut buf = vec![0u16; 1024];
    let n = unsafe { GetModuleFileNameW(Some(module().into()), &mut buf) } as usize;
    buf.truncate(n);
    buf
}

fn check(rc: WIN32_ERROR) -> Result<()> {
    if rc.is_ok() { Ok(()) } else { Err(rc.to_hresult().into()) }
}

fn set_string(parent: HKEY, sub: &str, name: Option<&str>, value: &[u16]) -> Result<()> {
    let mut key = HKEY::default();
    unsafe {
        check(RegCreateKeyExW(
            parent,
            &HSTRING::from(sub),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        ))?;
        let mut data: Vec<u16> = value.to_vec();
        data.push(0);
        let bytes = std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), data.len() * 2);
        let name = name.map(HSTRING::from);
        let rc = match &name {
            Some(n) => RegSetValueExW(key, n, None, REG_SZ, Some(bytes)),
            None => RegSetValueExW(key, PCWSTR::null(), None, REG_SZ, Some(bytes)),
        };
        let _ = RegCloseKey(key);
        check(rc)
    }
}

struct ComInit;

impl ComInit {
    fn new() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(ComInit)
    }
}

impl Drop for ComInit {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

// Probe: what each step of a registration without admin rights returns.
fn note(step: &str, r: &Result<()>) {
    use std::io::Write;
    let path = std::env::temp_dir().join("wingosen-register.txt");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{step}: {:?}", r.as_ref().map_err(|e| e.code()));
    }
}

pub fn register() -> Result<()> {
    let desc: Vec<u16> = DESCRIPTION.encode_utf16().collect();
    // The machine's classes need admin rights; without them the class goes
    // to the user's own (HKCU\Software\Classes), as a per-user install.
    let first = set_string(HKEY_CLASSES_ROOT, &clsid_key(), None, &desc);
    note("class in HKCR", &first);
    let (root, key) = match first {
        Ok(()) => (HKEY_CLASSES_ROOT, clsid_key()),
        Err(e) if e.code() == E_ACCESSDENIED => {
            let key = format!("Software\\Classes\\{}", clsid_key());
            let r = set_string(HKEY_CURRENT_USER, &key, None, &desc);
            note("class in HKCU", &r);
            r?;
            (HKEY_CURRENT_USER, key)
        }
        Err(e) => return Err(e),
    };
    let inproc = format!("{key}\\InprocServer32");
    set_string(root, &inproc, None, &dll_path())?;
    let apartment: Vec<u16> = "Apartment".encode_utf16().collect();
    set_string(root, &inproc, Some("ThreadingModel"), &apartment)?;

    let _com = ComInit::new()?;
    unsafe {
        let profiles: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        // Probe: VKey loads the substitute layout first.
        let loaded = LoadKeyboardLayoutW(windows_core::w!("00000409"), ACTIVATE_KEYBOARD_LAYOUT_FLAGS(KLF_NOTELLSHELL.0 | KLF_SUBSTITUTE_OK.0));
        note(&format!("LoadKeyboardLayoutW {loaded:?}"), &loaded.as_ref().map(|_| ()).map_err(|e| e.clone()));
        let hkl = loaded.unwrap_or(US_LAYOUT);
        let r = profiles.RegisterProfile(
            &CLSID_WINGOSEN,
            LANGID_VIETNAMESE,
            &PROFILE_WINGOSEN,
            &desc,
            &dll_path(),
            0,
            // Without a substitute, Windows pairs the TIP with its legacy
            // Vietnamese layout, which turns the number row into ă â ê ô...
            hkl,
            0,
            true,
            0,
        );
        note("RegisterProfile (loaded HKL)", &r);
        if r.is_err() {
            // Probe: VKey's fallback, the older interface.
            let old: ITfInputProcessorProfiles =
                CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
            let r = old.Register(&CLSID_WINGOSEN);
            note("Register", &r);
            r?;
            let r = old.AddLanguageProfile(&CLSID_WINGOSEN, LANGID_VIETNAMESE, &PROFILE_WINGOSEN, &desc, &dll_path(), 0);
            note("AddLanguageProfile", &r);
            r?;
            let r = old.SubstituteKeyboardLayout(&CLSID_WINGOSEN, LANGID_VIETNAMESE, &PROFILE_WINGOSEN, hkl);
            note("SubstituteKeyboardLayout", &r);
            let r = old.EnableLanguageProfile(&CLSID_WINGOSEN, LANGID_VIETNAMESE, &PROFILE_WINGOSEN, true);
            note("EnableLanguageProfile", &r);
            r?;
        }
        let categories: ITfCategoryMgr =
            CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
        for cat in &CATEGORIES {
            let r = categories.RegisterCategory(&CLSID_WINGOSEN, cat, &CLSID_WINGOSEN);
            note(&format!("RegisterCategory {cat:?}"), &r);
            r?;
        }
    }
    Ok(())
}

pub fn unregister() -> Result<()> {
    {
        let _com = ComInit::new()?;
        unsafe {
            if let Ok(categories) = CoCreateInstance::<_, ITfCategoryMgr>(
                &CLSID_TF_CategoryMgr,
                None,
                CLSCTX_INPROC_SERVER,
            ) {
                for cat in &CATEGORIES {
                    let _ = categories.UnregisterCategory(&CLSID_WINGOSEN, cat, &CLSID_WINGOSEN);
                }
            }
            if let Ok(profiles) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
                &CLSID_TF_InputProcessorProfiles,
                None,
                CLSCTX_INPROC_SERVER,
            ) {
                let _ = profiles.UnregisterProfile(
                    &CLSID_WINGOSEN,
                    LANGID_VIETNAMESE,
                    &PROFILE_WINGOSEN,
                    0,
                );
            }
            // UnregisterProfile leaves the TIP's empty keys under CTF\TIP;
            // the older interface removes the whole entry.
            if let Ok(profiles) = CoCreateInstance::<_, ITfInputProcessorProfiles>(
                &CLSID_TF_InputProcessorProfiles,
                None,
                CLSCTX_INPROC_SERVER,
            ) {
                let _ = profiles.Unregister(&CLSID_WINGOSEN);
            }
        }
    }
    // A per-user registration has its class under HKCU.
    let user = format!("Software\\Classes\\{}", clsid_key());
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(user)) };
    let rc = unsafe { RegDeleteTreeW(HKEY_CLASSES_ROOT, &HSTRING::from(clsid_key())) };
    if rc == ERROR_FILE_NOT_FOUND || rc.to_hresult() == E_ACCESSDENIED { Ok(()) } else { check(rc) }
}
