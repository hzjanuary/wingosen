//! Per-user settings under HKCU\Software\wingosen, read when the service
//! activates. Meant for testing; there is no settings UI yet.

use std::io::Write;

use windows::Win32::System::Diagnostics::Debug::OutputDebugStringW;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows_core::{HSTRING, w};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditMode {
    /// Edit in place; fall back to a composition in contexts that refuse it.
    Auto,
    /// Always edit in place.
    InPlace,
    /// Always use a composition with no display attribute.
    Composition,
}

pub fn edit_mode() -> EditMode {
    let mut buf = [0u16; 32];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\wingosen"),
            w!("Mode"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if rc.is_err() {
        return EditMode::Auto;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    match String::from_utf16_lossy(&buf[..len]).to_ascii_lowercase().as_str() {
        "inplace" => EditMode::InPlace,
        "composition" => EditMode::Composition,
        _ => EditMode::Auto,
    }
}

fn log_level() -> u32 {
    let mut value = 0u32;
    let mut size = 4u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\wingosen"),
            w!("Log"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if rc.is_ok() { value } else { 0 }
}

thread_local! {
    static LOG_LEVEL: u32 = log_level();
}

/// Like `log`, but only when Log >= 2: one line per key decision. Never
/// includes the typed text.
pub fn detail(msg: &str) {
    if LOG_LEVEL.with(|l| *l) >= 2 {
        write_line(msg);
    }
}

/// Writes to the debugger and, when HKCU\Software\wingosen\Log >= 1, to
/// %LOCALAPPDATA%\wingosen\tsf.log. Sandboxed apps cannot write there; the
/// failure is ignored.
pub fn log(msg: &str) {
    if LOG_LEVEL.with(|l| *l) >= 1 {
        write_line(msg);
    }
}

fn write_line(msg: &str) {
    let pid = std::process::id();
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let line = format!("[{exe}:{pid}] {msg}\n");
    unsafe { OutputDebugStringW(&HSTRING::from(line.as_str())) };
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        let dir = std::path::Path::new(&dir).join("wingosen");
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut f) =
            std::fs::OpenOptions::new().create(true).append(true).open(dir.join("tsf.log"))
        {
            let _ = f.write_all(line.as_bytes());
        }
    }
}
