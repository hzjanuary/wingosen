//! "Lưu nhật ký gõ": gathers the in-memory typing log of every app the input
//! method runs in, and this program's own, into one new file
//! %LOCALAPPDATA%\NgoSen\typing-YYYYMMDD-HHMMSS.log.
//!
//! Each apartment thread with the input method active has a message-only
//! window (wingosen-tsf's logwin.rs). Each is asked in turn with a short
//! timeout and answers with its lines in a WM_COPYDATA to a window made for
//! this save. Apps that hang, or run as administrator (Windows keeps this
//! program's messages from them), are listed in the header as giving no
//! answer. Apps with fewer rights (app containers, low integrity) answer
//! like the others: the saver's window lets WM_COPYDATA through from them.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::hash::{BuildHasher, Hasher};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowExW, GetWindowThreadProcessId,
    HWND_MESSAGE, MSGFLT_ALLOW, RegisterClassW, SMTO_ABORTIFHUNG, SMTO_ERRORONEXIT, SendMessageTimeoutW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_COPYDATA, WNDCLASSW,
};
use windows_core::{PCWSTR, PWSTR, w};
use wingosen_typing::typing_log;

use crate::sys;

/// The DLL's windows. Must match wingosen-tsf's logwin.rs `CLASS`.
const RING_CLASS: PCWSTR = w!("NgoSenTypingLog");
/// The window answers come to. Must match wingosen-tsf's logwin.rs.
const SAVER_CLASS: PCWSTR = w!("NgoSenLogSaver");
/// wParam: the saver's window; lParam: the token. Must match wingosen-tsf's
/// logwin.rs `MSG_DUMP`.
const MSG_DUMP: u32 = WM_APP + 0x120;
/// How long one app may take to answer.
const ASK_MS: u32 = 1000;
/// Apps not asked by then are listed as giving no answer.
const ALL_WITHIN: Duration = Duration::from_secs(8);
/// No more windows than this are asked.
const MAX_WINDOWS: usize = 1024;
pub enum Saved {
    /// The file, and whether any app's lines are in it: without them it
    /// only names the apps that did not answer.
    File(PathBuf, bool),
    Nothing,
    Busy,
    Failed(String),
}

thread_local! {
    static COLLECTING: RefCell<Option<typing_log::Collector>> = const { RefCell::new(None) };
}

unsafe extern "system" fn saver_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg != WM_COPYDATA {
        return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    }
    let Some(data) = (unsafe { (lp.0 as *const COPYDATASTRUCT).as_ref() }) else { return LRESULT(0) };
    let len = data.cbData as usize;
    if len > typing_log::MAX_PART || (len > 0 && data.lpData.is_null()) {
        return LRESULT(0);
    }
    let bytes: &[u8] = if len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data.lpData as *const u8, len) } };
    let taken = COLLECTING.with_borrow_mut(|c| c.as_mut().is_some_and(|c| c.offer(data.dwData, bytes)));
    LRESULT(taken as isize)
}

fn saver_window() -> Option<HWND> {
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    let class = WNDCLASSW { lpfnWndProc: Some(saver_proc), hInstance: instance.into(), lpszClassName: SAVER_CLASS, ..Default::default() };
    // Fails harmlessly at the second save: the class is already there.
    unsafe { RegisterClassW(&class) };
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            SAVER_CLASS,
            None,
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )
    }
    .ok()?;
    // Apps with fewer rights may answer only when this window allows it.
    let _ = unsafe { ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW, None) };
    Some(hwnd)
}

fn ring_windows() -> Vec<HWND> {
    let mut found = Vec::new();
    let mut after: Option<HWND> = None;
    while found.len() < MAX_WINDOWS {
        match unsafe { FindWindowExW(Some(HWND_MESSAGE), after, RING_CLASS, PCWSTR::null()) } {
            Ok(h) if !h.0.is_null() => {
                found.push(h);
                after = Some(h);
            }
            _ => break,
        }
    }
    found
}

/// "exe:pid" of a process that gave no answer.
fn process_name(pid: u32) -> String {
    let name = (|| {
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let read = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len) };
        unsafe {
            let _ = CloseHandle(process);
        }
        read.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().map(str::to_owned)
    })();
    format!("{}:{pid}", name.unwrap_or_else(|| "?".into()))
}

/// The local time's distance from UTC now, in milliseconds.
fn utc_offset_ms() -> i64 {
    let mut tz = TIME_ZONE_INFORMATION::default();
    // TIME_ZONE_ID_DAYLIGHT
    let bias = match unsafe { GetTimeZoneInformation(&mut tz) } {
        2 => tz.Bias + tz.DaylightBias,
        u32::MAX => 0,
        _ => tz.Bias + tz.StandardBias,
    };
    -(bias as i64) * 60_000
}

/// Asks every app for its lines and writes the file.
pub fn save() -> Saved {
    if COLLECTING.with_borrow(|c| c.is_some()) {
        return Saved::Busy;
    }
    let Some(saver) = saver_window() else { return Saved::Failed("no window".into()) };
    COLLECTING.with_borrow_mut(|c| *c = Some(typing_log::Collector::new(typing_log::MAX_SAVE_BYTES)));
    let random = std::collections::hash_map::RandomState::new();
    let start = Instant::now();
    let mut answered = BTreeSet::new();
    let mut missed = BTreeSet::new();
    for hwnd in ring_windows() {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        // One window per thread, one ring per process.
        if pid == 0 || answered.contains(&pid) {
            continue;
        }
        if start.elapsed() > ALL_WITHIN {
            missed.insert(pid);
            continue;
        }
        // A token per question, 32 bits: a 32-bit app gets lParam cut to 32
        // bits and answers with that.
        let mut h = random.build_hasher();
        h.write_usize(hwnd.0 as usize);
        let token = h.finish() as u32 as usize;
        COLLECTING.with_borrow_mut(|c| c.as_mut().map(|c| c.ask(token)));
        let mut result = 0usize;
        unsafe {
            SendMessageTimeoutW(
                hwnd,
                MSG_DUMP,
                WPARAM(saver.0 as usize),
                LPARAM(token as isize),
                SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
                ASK_MS,
                Some(&mut result),
            )
        };
        if COLLECTING.with_borrow_mut(|c| c.as_mut().is_some_and(|c| c.done())) {
            answered.insert(pid);
            missed.remove(&pid);
        } else {
            missed.insert(pid);
        }
    }
    let _ = unsafe { DestroyWindow(saver) };
    let parts = COLLECTING.with_borrow_mut(|c| c.take()).map(|c| c.into_parts()).unwrap_or_default();
    let mut decoded: Vec<_> = parts.iter().map(|p| typing_log::decode(p)).collect();
    // This program's own lines alone tell nothing about typing.
    let from_apps = decoded.iter().any(|p| !p.is_empty());
    decoded.push(typing_log::decode(&typing_log::snapshot()));
    let lines = typing_log::merge(decoded);
    let missed: Vec<String> = missed.into_iter().map(process_name).collect();
    sys::log(&format!(
        "tray: typing log gathered, {} apps answered, {} did not, {} lines, {} ms",
        answered.len(),
        missed.len(),
        lines.len(),
        start.elapsed().as_millis()
    ));
    if !from_apps && missed.is_empty() {
        return Saved::Nothing;
    }
    let offset = utc_offset_ms();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
        + offset;
    let windows = sys::windows_version();
    let header = typing_log::Header {
        version: env!("CARGO_PKG_VERSION"),
        windows: &windows,
        saved_local_ms: now,
        answered: answered.len(),
        missed: &missed,
    };
    let text = typing_log::render(&header, &lines, offset);
    let saved = match write_new(&typing_log::file_name(now), text.as_bytes()) {
        Ok(file) => Saved::File(file, from_apps),
        Err(e) => Saved::Failed(e),
    };
    remove_old_logs();
    saved
}

/// Keeps the newest `KEEP_SAVED` typing logs: a save may be asked for by
/// any app, and each one writes a file.
fn remove_old_logs() {
    let Some(dir) = data_dir() else { return };
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    let names: Vec<String> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    for name in typing_log::old_saved_logs(&names, typing_log::KEEP_SAVED) {
        if let Err(e) = std::fs::remove_file(dir.join(&name)) {
            sys::log(&format!("tray: old typing log not removed: {e}"));
        }
    }
}

fn data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| std::path::Path::new(&base).join("NgoSen"))
}

/// Writes a file that did not exist; a second save in the same second gets
/// "-2" and so on.
fn write_new(name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    use std::io::Write;
    let Some(dir) = data_dir() else { return Err("no LOCALAPPDATA".into()) };
    let _ = std::fs::create_dir_all(&dir);
    let stem = name.trim_end_matches(".log");
    let mut last = String::new();
    for n in 1..100 {
        let file = if n == 1 { dir.join(name) } else { dir.join(format!("{stem}-{n}.log")) };
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&file) {
            Ok(mut f) => {
                return f.write_all(bytes).map(|()| file).map_err(|e| e.to_string());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                last = e.to_string();
                break;
            }
        }
    }
    Err(last)
}

/// Opens Explorer with the file selected.
pub fn show(file: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    let started = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", file.display())).spawn();
    if let Err(e) = started {
        sys::log(&format!("tray: explorer did not start: {e}"));
    }
}
