//! HKCU\Software\NgoSen.

use crate::store::{Area, Registry, Value};
use crate::sys::{USER, text_at, wide};
use std::io::{Error, Result};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Authorization::*;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::System::Registry::*;

const MAIN: &str = r"Software\NgoSen";
const MACROS: &str = r"Software\NgoSen\Macros";
/// The right to change who may open a key.
const WRITE_DAC: u32 = 0x40000;

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

fn check(code: WIN32_ERROR) -> Result<()> {
    if code == ERROR_SUCCESS { Ok(()) } else { Err(Error::from_raw_os_error(code as i32)) }
}

fn open(root: HKEY, path: &str) -> Result<Option<Key>> {
    let mut k = null_mut();
    match unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ, &mut k) } {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
        code => check(code).map(|()| Some(Key(k))),
    }
}

fn query(k: &Key, name: &str) -> Result<Option<Value>> {
    let name = wide(name);
    let mut data = vec![0u8; 256];
    loop {
        let (mut kind, mut n) = (0, data.len() as u32);
        match unsafe { RegQueryValueExW(k.0, name.as_ptr(), null_mut(), &mut kind, data.as_mut_ptr(), &mut n) } {
            ERROR_FILE_NOT_FOUND => return Ok(None),
            // It may grow again before the next try.
            ERROR_MORE_DATA => data.resize(n as usize + 256, 0),
            code => {
                check(code)?;
                data.truncate(n as usize);
                return Ok(Some(Value { kind, data }));
            }
        }
    }
}

fn create(path: &str, access: REG_SAM_FLAGS, rules: *const SECURITY_ATTRIBUTES) -> Result<Key> {
    let mut k = null_mut();
    let made = unsafe {
        RegCreateKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, null(), 0, access, rules, &mut k, null_mut())
    };
    check(made).map(|()| Key(k))
}

/// A text value of the machine's, as Windows' own version number.
pub fn machine_text(path: &str, name: &str) -> Option<String> {
    query(&open(HKEY_LOCAL_MACHINE, path).ok()??, name).ok()??.as_text()
}

/// The user's settings.
pub struct User;

impl Registry for User {
    fn read(&self, area: Area, name: &str) -> Result<Option<Value>> {
        let path = if area == Area::Macros { MACROS } else { MAIN };
        open(HKEY_CURRENT_USER, path)?.map_or(Ok(None), |k| query(&k, name))
    }

    fn write(&mut self, area: Area, name: &str, value: Option<&Value>) -> Result<()> {
        let k = if area == Area::Macros { macros_key()? } else { create(MAIN, KEY_WRITE, null())? };
        let name = wide(name);
        match value {
            Some(v) => {
                check(unsafe { RegSetValueExW(k.0, name.as_ptr(), 0, v.kind, v.data.as_ptr(), v.data.len() as u32) })
            }
            None => match unsafe { RegDeleteValueW(k.0, name.as_ptr()) } {
                ERROR_FILE_NOT_FOUND => Ok(()),
                code => check(code),
            },
        }
    }
}

/// Memory Windows gave, freed with this.
struct Local(*mut core::ffi::c_void);
impl Drop for Local {
    fn drop(&mut self) {
        unsafe { LocalFree(self.0) };
    }
}

/// The macro key for writing. Only the user, the system and administrators may open it: macros may
/// hold addresses or account numbers, so it does not inherit the read the installer gives app
/// containers on the key above. Start search then types without them.
fn macros_key() -> Result<Key> {
    if USER.is_empty() {
        return Err(Error::other("this account's SID is unknown"));
    }
    create(MAIN, KEY_WRITE, null())?;
    let own = format!("D:P(A;CI;KA;;;{})(A;CI;KA;;;SY)(A;CI;KA;;;BA)", *USER);
    unsafe {
        let mut rules = null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide(&own).as_ptr(),
            SDDL_REVISION_1,
            &mut rules,
            null_mut(),
        ) == 0
        {
            return Err(Error::last_os_error());
        }
        let rules = Local(rules);
        let with = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: rules.0,
            bInheritHandle: 0,
        };
        // Made with its own rules: one that inherits for a moment can be opened in that moment.
        let k = create(MACROS, KEY_READ | KEY_WRITE | WRITE_DAC, &with)?;
        // One made otherwise (by hand, or by an early build) gets the same rules.
        if !is_private(&k)? {
            check(RegSetKeySecurity(k.0, DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION, rules.0))?;
        }
        Ok(k)
    }
}

/// Whether nobody but the three above has rights on the key, and it inherits none.
fn is_private(k: &Key) -> Result<bool> {
    unsafe {
        let (mut acl, mut sd) = (null_mut::<ACL>(), null_mut());
        check(GetSecurityInfo(
            k.0,
            SE_REGISTRY_KEY,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            &mut acl,
            null_mut(),
            &mut sd,
        ))?;
        let sd = Local(sd);
        let (mut control, mut revision) = (0, 0);
        if GetSecurityDescriptorControl(sd.0, &mut control, &mut revision) == 0 {
            return Err(Error::last_os_error());
        }
        if control & SE_DACL_PROTECTED == 0 || acl.is_null() {
            return Ok(false);
        }
        for i in 0..(*acl).AceCount as u32 {
            let (mut ace, mut sid) = (null_mut(), null_mut());
            if GetAce(acl, i, &mut ace) == 0 {
                return Err(Error::last_os_error());
            }
            let ace = ace.cast::<ACCESS_ALLOWED_ACE>();
            // 0: an entry that allows. The others are laid out differently.
            if (*ace).Header.AceType != 0 || ConvertSidToStringSidW((&raw mut (*ace).SidStart).cast(), &mut sid) == 0 {
                return Ok(false);
            }
            let sid = Local(sid.cast());
            let text = text_at(sid.0.cast());
            if ![USER.as_str(), "S-1-5-18", "S-1-5-32-544"].contains(&text.as_str()) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
