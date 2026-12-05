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

/// How a word is rewritten in apps that only speak IMM32 (TSF gives them a
/// transitory context, which does not hold the document). Experimental: the
/// variants exist to be measured against each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transitory {
    /// Treat the context like any other.
    Off,
    /// Ask the app to select the old letters, then commit the new ones.
    Reconvert,
    /// Send Backspace to the window directly, then commit the new letters.
    Message,
    /// Send Backspace and the new letters to the window directly.
    MessageChars,
    /// Queue fake keys with SendInput.
    SendInput,
}

fn string_value(name: &windows_core::PCWSTR) -> Option<String> {
    // Room for process lists such as RememberProcs; a longer value fails
    // the read as a whole (ERROR_MORE_DATA).
    let mut buf = [0u16; 1024];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\wingosen"),
            *name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if rc.is_err() {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]).to_ascii_lowercase())
}

pub fn edit_mode() -> EditMode {
    match string_value(&w!("Mode")).as_deref() {
        Some("inplace") => EditMode::InPlace,
        Some("composition") => EditMode::Composition,
        _ => EditMode::Auto,
    }
}

pub fn transitory() -> Transitory {
    match string_value(&w!("Transitory")).as_deref() {
        Some("reconvert") => Transitory::Reconvert,
        Some("message") => Transitory::Message,
        Some("messagechars") => Transitory::MessageChars,
        Some("sendinput") => Transitory::SendInput,
        _ => Transitory::Off,
    }
}

/// Which transitory contexts take the window path (experimental).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Any transitory context whose window answers a document feed.
    Transitory,
    /// Only contexts Windows builds for IMM32 apps (CUAS).
    Emulated,
}

pub fn route() -> Route {
    match string_value(&w!("Route")).as_deref() {
        Some("emulated") => Route::Emulated,
        _ => Route::Transitory,
    }
}

/// Whether the in-place path ignores a letter after the caret (VS Code and
/// MarkText keep stale text there). Experimental.
pub fn ignore_after_caret() -> bool {
    dword_value(&w!("IgnoreAfterCaret")) == Some(1)
}

/// Whether consoles type directly, rewriting words with DEL characters
/// (experimental). Without it a console types raw letters.
pub fn console_del() -> bool {
    string_value(&w!("Console")).as_deref() == Some("del")
}

/// Whether this process is listed in ConsoleProcs (experimental): a
/// space-separated list of executable names to treat as consoles, for
/// terminals such as Alacritty that drop committed text but do not say so.
pub fn listed_console() -> bool {
    listed(&w!("ConsoleProcs"))
}

/// Whether this process is listed in RememberProcs (experimental): apps
/// whose composition is slow to draw (IntelliJ: 25 ms a letter) and that do
/// not report their text. The word is kept from the keys, letters that do
/// not change it go straight to the app, and a changed word is rewritten
/// with Backspace and characters sent to the window.
pub fn listed_remember() -> bool {
    listed(&w!("RememberProcs"))
}

/// EXPERIMENT: RememberVia=input rewrites with SendInput instead of
/// messages sent to the window.
pub fn remember_input() -> bool {
    string_value(&w!("RememberVia")).as_deref() == Some("input")
}

/// Whether the space-separated executable names in this value include ours.
fn listed(name: &windows_core::PCWSTR) -> bool {
    let Some(list) = string_value(name) else { return false };
    let Some(exe) = std::env::current_exe().ok().and_then(|p| p.file_name()?.to_str().map(str::to_ascii_lowercase))
    else {
        return false;
    };
    list.split_whitespace().any(|name| name == exe)
}

fn dword_value(name: &windows_core::PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut size = 4u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\wingosen"),
            *name,
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    rc.is_ok().then_some(value)
}

thread_local! {
    static LOG_LEVEL: u32 = dword_value(&w!("Log")).unwrap_or(0);
}

pub fn detail_on() -> bool {
    LOG_LEVEL.with(|l| *l) >= 2
}

/// Like `log`, but only when Log >= 2: one line per key decision. Never
/// includes the typed text.
pub fn detail(msg: &str) {
    if detail_on() {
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
