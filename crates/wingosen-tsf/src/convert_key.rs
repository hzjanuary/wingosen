//! The conversion hotkey (Chuyển mã in an app): copies the selection with
//! Ctrl+C, converts it with the saved settings, pastes the result with
//! Ctrl+V, then gives the user's clipboard back. Every step runs from a timer
//! on the app's own thread, so the app handles our keys between steps.
//!
//! The keys go out only once the hotkey is let go: with Ctrl and Shift still
//! held, the app would read Ctrl+Shift+C.
use std::cell::RefCell;

use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_CONTROL, VK_F9, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows_core::w;
use wingosen_typing::ConvertMiss;

use crate::config;

const CF_UNICODETEXT: u32 = 13;
const TICK_MS: u32 = 20;
/// How long the hotkey may stay down before the run gives up.
const RELEASE_MS: u64 = 3000;
/// How long the app may take to put the selection on the clipboard.
const COPY_MS: u64 = 1500;
/// How long the result stays on the clipboard for the app to paste it.
const PASTE_MS: u64 = 500;
/// The most the clipboard's formats may weigh to be kept and given back.
const KEEP_BYTES: usize = 64 << 20;

enum Step {
    /// Waiting for the hotkey's keys to go up.
    Release,
    /// Ctrl+C sent; waiting for the clipboard to change from `seq`.
    Copy { seq: u32, since: u64 },
    /// The result set and Ctrl+V sent; `seq` is the clipboard holding it.
    Paste { seq: u32, since: u64 },
}

struct Run {
    step: Step,
    started: u64,
    timer: usize,
    /// The user's clipboard, to give back; None until read.
    saved: Option<Vec<(u32, Vec<u8>)>>,
}

thread_local! {
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
}

/// Starts a conversion; a press while one runs is dropped.
pub fn start() {
    if RUN.with_borrow(|r| r.is_some()) {
        return;
    }
    let timer = unsafe { SetTimer(None, 0, TICK_MS, Some(tick)) };
    if timer == 0 {
        config::log("convert key: no timer");
        return;
    }
    RUN.set(Some(Run { step: Step::Release, started: now(), timer, saved: None }));
    config::log("convert key: pressed");
}

unsafe extern "system" fn tick(_hwnd: HWND, _msg: u32, _id: usize, _time: u32) {
    // A panic must not unwind into the app's message loop.
    if std::panic::catch_unwind(step).is_err() {
        finish();
        config::log("panic in convert key");
    }
}

fn step() {
    let Some(next) = RUN.with_borrow_mut(|r| r.as_mut().map(advance)) else { return };
    match next {
        Next::Wait => {}
        Next::Done => {
            finish();
            config::log("convert key: done");
        }
        Next::Miss(miss) => {
            give_back();
            finish();
            config::log(&format!("convert key: {miss:?}"));
            crate::notice::show("Chưa chuyển mã", &miss.message());
        }
    }
}

enum Next {
    Wait,
    Done,
    Miss(ConvertMiss),
}

fn advance(run: &mut Run) -> Next {
    let t = now();
    match run.step {
        Step::Release => {
            if keys_down() {
                return if t - run.started > RELEASE_MS { Next::Miss(ConvertMiss::KeysHeld) } else { Next::Wait };
            }
            if run.saved.is_none() {
                match read_all() {
                    Some(saved) => run.saved = Some(saved),
                    None if t - run.started > RELEASE_MS => return Next::Miss(ConvertMiss::ClipboardBusy),
                    None => return Next::Wait,
                }
            }
            let seq = unsafe { GetClipboardSequenceNumber() };
            if !chord(0x43) {
                config::log("convert key: Ctrl+C not sent");
            }
            run.step = Step::Copy { seq, since: t };
            Next::Wait
        }
        Step::Copy { seq, since } => {
            if unsafe { GetClipboardSequenceNumber() } == seq {
                return if t - since > COPY_MS { Next::Miss(ConvertMiss::NothingCopied) } else { Next::Wait };
            }
            if line_copy() {
                return Next::Miss(ConvertMiss::NothingCopied);
            }
            let text = match read_text() {
                Ok(Some(text)) => text,
                Ok(None) => return Next::Miss(ConvertMiss::NotText),
                Err(()) if t - since > COPY_MS => return Next::Miss(ConvertMiss::ClipboardBusy),
                Err(()) => return Next::Wait,
            };
            let settings = config::convert_settings();
            if wingosen_typing::not_in_source(&text, &settings) {
                return Next::Miss(ConvertMiss::NotInSource { from: settings.from });
            }
            let converted = wingosen_typing::convert(&text, &settings);
            let Some(converted) = converted.filter(|c| *c != text) else {
                return Next::Miss(ConvertMiss::Unchanged { from: settings.from });
            };
            if !write(&[(CF_UNICODETEXT, utf16z(&converted))]) {
                return Next::Miss(ConvertMiss::ClipboardBusy);
            }
            let seq = unsafe { GetClipboardSequenceNumber() };
            if !chord(0x56) {
                config::log("convert key: Ctrl+V not sent");
            }
            config::log(&format!("convert key: {} units copied, {} pasted", text.encode_utf16().count(), converted.encode_utf16().count()));
            run.step = Step::Paste { seq, since: t };
            Next::Wait
        }
        Step::Paste { seq, since } => {
            if t - since < PASTE_MS {
                return Next::Wait;
            }
            // Something else wrote to the clipboard since: leave it.
            if unsafe { GetClipboardSequenceNumber() } == seq {
                give_back_from(run);
            } else {
                run.saved = None;
            }
            Next::Done
        }
    }
}

fn finish() {
    if let Some(run) = RUN.take() {
        let _ = unsafe { KillTimer(None, run.timer) };
    }
}

/// Puts the user's clipboard back after a run that changed it.
fn give_back() {
    RUN.with_borrow_mut(|r| {
        if let Some(run) = r.as_mut() {
            // Once the app copied the selection, the clipboard holds it, not
            // what the user copied.
            let changed = match run.step {
                Step::Release => false,
                Step::Copy { seq, .. } => (unsafe { GetClipboardSequenceNumber() }) != seq,
                Step::Paste { .. } => true,
            };
            if changed {
                give_back_from(run);
            }
        }
    });
}

fn give_back_from(run: &mut Run) {
    if let Some(saved) = run.saved.take()
        && !write(&saved)
    {
        config::log("convert key: clipboard not given back");
    }
}

/// Whether a key of the hotkey is still down.
fn keys_down() -> bool {
    [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_F9].iter().any(|vk| unsafe { GetAsyncKeyState(vk.0 as i32) } < 0)
}

/// Sends Ctrl and the key, both let go. Shift and Alt are let go first,
/// under Ctrl so a lone Alt release opens no menu: an app that still reads
/// them down would take Ctrl+Shift+V, which pastes nothing in Word.
fn chord(vk: u16) -> bool {
    let key = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let inputs = [
        key(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
        key(VK_SHIFT, KEYEVENTF_KEYUP),
        key(VK_MENU, KEYEVENTF_KEYUP),
        key(VIRTUAL_KEY(vk), KEYBD_EVENT_FLAGS(0)),
        key(VIRTUAL_KEY(vk), KEYEVENTF_KEYUP),
        key(VK_CONTROL, KEYEVENTF_KEYUP),
    ];
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    sent as usize == inputs.len()
}

/// Formats whose data is not a block of memory, or that Windows makes from
/// another format, are not kept.
fn keepable(format: u32) -> bool {
    !matches!(format, 2 | 3 | 9 | 14 | 0x80 | 0x82 | 0x83 | 0x8E | 0x200..=0x3FF)
}

/// Every format on the clipboard as bytes; None while another program
/// holds it open.
fn read_all() -> Option<Vec<(u32, Vec<u8>)>> {
    unsafe { OpenClipboard(None) }.ok()?;
    let mut all = Vec::new();
    let mut total = 0;
    let mut format = 0;
    loop {
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            break;
        }
        if !keepable(format) {
            continue;
        }
        if let Some(bytes) = unsafe { GetClipboardData(format) }.ok().and_then(bytes_of) {
            total += bytes.len();
            if total > KEEP_BYTES {
                config::log("convert key: clipboard too large to keep whole");
                break;
            }
            all.push((format, bytes));
        }
    }
    let _ = unsafe { CloseClipboard() };
    Some(all)
}

/// Whether the copy was of a whole line for want of a selection (VS Code).
fn line_copy() -> bool {
    if unsafe { OpenClipboard(None) }.is_err() {
        return false;
    }
    let format = unsafe { RegisterClipboardFormatW(w!("Chromium Web Custom MIME Data Format")) };
    let data = unsafe { GetClipboardData(format) }.ok().and_then(bytes_of);
    let _ = unsafe { CloseClipboard() };
    data.is_some_and(|d| wingosen_typing::copied_without_selection(&d))
}

/// The clipboard's text; Ok(None) when it holds none, Err while busy.
fn read_text() -> Result<Option<String>, ()> {
    unsafe { OpenClipboard(None) }.map_err(|_| ())?;
    let bytes = unsafe { GetClipboardData(CF_UNICODETEXT) }.ok().and_then(bytes_of);
    let _ = unsafe { CloseClipboard() };
    Ok(bytes.map(|b| {
        let units: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
        String::from_utf16_lossy(&units)
    }))
}

fn bytes_of(handle: HANDLE) -> Option<Vec<u8>> {
    let mem = HGLOBAL(handle.0);
    let size = unsafe { GlobalSize(mem) };
    let p = unsafe { GlobalLock(mem) };
    if p.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(p.cast::<u8>(), size) }.to_vec();
    let _ = unsafe { GlobalUnlock(mem) };
    Some(bytes)
}

/// Replaces the clipboard with `formats`, kept out of clipboard history and
/// the cloud clipboard: neither the result nor the user's own text, put back,
/// is a new copy.
fn write(formats: &[(u32, Vec<u8>)]) -> bool {
    if unsafe { OpenClipboard(None) }.is_err() {
        return false;
    }
    let mut ok = unsafe { EmptyClipboard() }.is_ok();
    let zero = 0u32.to_le_bytes().to_vec();
    let private = [
        (unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) }, zero.clone()),
        (unsafe { RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")) }, zero.clone()),
        (unsafe { RegisterClipboardFormatW(w!("CanUploadToCloudClipboard")) }, zero),
    ];
    for (format, bytes) in formats.iter().chain(private.iter()) {
        ok &= set(*format, bytes);
    }
    let _ = unsafe { CloseClipboard() };
    ok
}

fn set(format: u32, bytes: &[u8]) -> bool {
    let Ok(mem) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) }) else { return false };
    let p = unsafe { GlobalLock(mem) };
    if p.is_null() {
        return false;
    }
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), p.cast::<u8>(), bytes.len()) };
    let _ = unsafe { GlobalUnlock(mem) };
    // The clipboard owns the memory once set.
    unsafe { SetClipboardData(format, Some(HANDLE(mem.0))) }.is_ok()
}

fn utf16z(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn now() -> u64 {
    crate::service::now_ms()
}
