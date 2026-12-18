//! Tells Ngo Sen's background program (ngosen-tray) whether the input method
//! is on in this thread. Windows lets no other process see which keyboard a
//! thread uses (GetActiveProfile and the activation sink only report the
//! caller's own; measured 2026-12-14), so the program learns it from here.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, GUID_TFCAT_TIP_KEYBOARD, ITfInputProcessorProfileMgr, TF_INPUTPROCESSORPROFILE,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP};
use windows_core::{PCWSTR, w};

/// The program's hidden window. Must match ngosen-tray's `WINDOW_CLASS`.
const WINDOW_CLASS: PCWSTR = w!("NgoSenTray");
/// wParam: the thread id; lParam: 1 on, 0 off, 2 the thread ended with
/// Ngo Sen still chosen. Must match ngosen-tray's `MSG_STATE`.
const MSG_STATE: u32 = WM_APP + 0x100;
/// Asks the program to save the typing log ("Lưu nhật ký gõ"). Must match
/// ngosen-tray's `MSG_SAVE_LOG`.
const MSG_SAVE_LOG: u32 = WM_APP + 0x101;

fn window() -> Option<HWND> {
    unsafe { FindWindowW(WINDOW_CLASS, PCWSTR::null()) }.ok().filter(|h| !h.0.is_null())
}

/// Asks the program to save the typing log; false when it is not running or
/// the message is refused.
pub fn ask_to_save_log() -> bool {
    window().is_some_and(|hwnd| unsafe { PostMessageW(Some(hwnd), MSG_SAVE_LOG, WPARAM(0), LPARAM(0)) }.is_ok())
}

/// Whether Ngo Sen is still the keyboard chosen in this thread. Asked when the
/// service is taken off it: another one is chosen by then when the user
/// switched, Ngo Sen still when the thread is ending (measured 2026-12-18).
pub fn still_chosen() -> bool {
    /// The layout Ngo Sen runs over, for when the profile cannot be read.
    const HKL_NGOSEN: u32 = 0x0409_042A;
    let mut profile = TF_INPUTPROCESSORPROFILE::default();
    let read = unsafe { CoCreateInstance::<_, ITfInputProcessorProfileMgr>(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) }
        .and_then(|mgr| unsafe { mgr.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut profile) });
    match read {
        Ok(()) => profile.clsid == crate::CLSID_WINGOSEN,
        Err(_) => unsafe { GetKeyboardLayout(0) }.0 as usize as u32 == HKL_NGOSEN,
    }
}

pub fn tell(on: bool) {
    post_state(on as isize);
}

/// Tells that this thread ends, which is no switch.
pub fn tell_ended() {
    post_state(2);
}

/// Posts this thread's state; nothing happens when the program is not
/// running or the message is refused (an app container may not find it).
fn post_state(state: isize) {
    if let Some(hwnd) = window() {
        let tid = unsafe { GetCurrentThreadId() };
        let _ = unsafe { PostMessageW(Some(hwnd), MSG_STATE, WPARAM(tid as usize), LPARAM(state)) };
    }
}
