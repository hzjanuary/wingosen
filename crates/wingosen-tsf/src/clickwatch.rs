//! Notices mouse clicks in this thread's windows. A click can move the caret,
//! so a word kept from the keys alone is then no longer the one before it.
use std::cell::Cell;

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HHOOK, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_MBUTTONDOWN, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_NCLBUTTONDOWN, WM_RBUTTONDOWN, WM_XBUTTONDOWN,
};

thread_local! {
    static HOOK: Cell<Option<HHOOK>> = const { Cell::new(None) };
    static CLICKED: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<u32> = const { Cell::new(0) };
    static PRESSES: Cell<u32> = const { Cell::new(0) };
    static STARTS: Cell<u32> = const { Cell::new(0) };
}

unsafe extern "system" fn on_mouse(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0
        && matches!(
            wp.0 as u32,
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_NCLBUTTONDOWN
        )
    {
        CLICKED.set(true);
        COUNT.set(COUNT.get().wrapping_add(1));
        PRESSES.set(PRESSES.get().wrapping_add(1));
    }
    // Ctrl+Shift+wheel is a shortcut (zoom) but does not move the caret.
    if code >= 0 && matches!(wp.0 as u32, WM_MOUSEWHEEL | WM_MOUSEHWHEEL) {
        COUNT.set(COUNT.get().wrapping_add(1));
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

/// How many times the watch has started on this thread: clicks between
/// two starts were not seen.
pub fn starts() -> u32 {
    STARTS.get()
}

/// Starts watching this thread's mouse messages. Returns false when the hook
/// cannot be set; a word kept from the keys is then not safe to rewrite.
pub fn start() -> bool {
    if HOOK.get().is_some() {
        return true;
    }
    // No module for a hook on a thread of this process: naming the DLL
    // takes a slot in a session-wide table of hook modules, and each build
    // has a new DLL name; once the table is full the hook fails (0x7E).
    let hook = unsafe { SetWindowsHookExW(WH_MOUSE, Some(on_mouse), None, GetCurrentThreadId()) };
    match hook {
        Ok(h) => {
            HOOK.set(Some(h));
            STARTS.set(STARTS.get().wrapping_add(1));
            true
        }
        Err(e) => {
            crate::config::detail(&format!("click watch not started: {e}"));
            false
        }
    }
}

/// Stops watching; the hook procedure lives in this DLL.
pub fn stop() {
    if let Some(h) = HOOK.take() {
        let _ = unsafe { UnhookWindowsHookEx(h) };
    }
    CLICKED.set(false);
}

/// Whether a click came since the last call.
pub fn take() -> bool {
    CLICKED.replace(false)
}

/// Mouse buttons pressed so far, wheel turns left out: a press can move the
/// caret, select or paste; a wheel turn only scrolls.
pub fn presses() -> u32 {
    PRESSES.get()
}

/// Clicks and wheel turns seen so far; compared before and after, it does
/// not clear the flag `take` reads.
pub fn count() -> u32 {
    COUNT.get()
}
