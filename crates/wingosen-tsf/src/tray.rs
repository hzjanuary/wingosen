//! Tells Ngo Sen's background program (ngosen-tray) whether the input method
//! is on in this thread. Windows lets no other process see which keyboard a
//! thread uses (GetActiveProfile and the activation sink only report the
//! caller's own; measured 2026-12-14), so the program learns it from here.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP};
use windows_core::{PCWSTR, w};

/// The program's hidden window. Must match ngosen-tray's `WINDOW_CLASS`.
const WINDOW_CLASS: PCWSTR = w!("NgoSenTray");
/// wParam: the thread id; lParam: 1 on, 0 off. Must match ngosen-tray's
/// `MSG_STATE`.
const MSG_STATE: u32 = WM_APP + 0x100;
/// Asks the program to save the typing log ("Lưu nhật ký gõ"). Must match
/// ngosen-tray's `MSG_SAVE_LOG`.
const MSG_SAVE_LOG: u32 = WM_APP + 0x101;

fn window() -> Option<HWND> {
    unsafe { FindWindowW(WINDOW_CLASS, PCWSTR::null()) }.ok().filter(|h| !h.0.is_null())
}

/// Posts this thread's state; nothing happens when the program is not
/// running or the message is refused (an app container may not find it).
/// Asks the program to save the typing log; false when it is not running or
/// the message is refused.
pub fn ask_to_save_log() -> bool {
    window().is_some_and(|hwnd| unsafe { PostMessageW(Some(hwnd), MSG_SAVE_LOG, WPARAM(0), LPARAM(0)) }.is_ok())
}

pub fn tell(on: bool) {
    if let Some(hwnd) = window() {
        let tid = unsafe { GetCurrentThreadId() };
        let _ = unsafe { PostMessageW(Some(hwnd), MSG_STATE, WPARAM(tid as usize), LPARAM(on as isize)) };
    }
}
