//! A short notice in the corner of the screen, drawn by the input method in
//! the app's own thread: a taskbar balloon from a borrowed icon showed
//! nothing on Windows 11. It takes no focus, and leaves after a few seconds
//! or at a click.
use std::cell::RefCell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DT_CALCRECT, DT_NOPREFIX, DT_WORDBREAK, DeleteObject, DrawTextW, EndPaint,
    FW_NORMAL, FW_SEMIBOLD, FillRect, FrameRect, GetDC, GetMonitorInfoW, HDC, HFONT, HGDIOBJ, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MonitorFromWindow, PAINTSTRUCT, ReleaseDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DROPSHADOW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetForegroundWindow, HWND_TOPMOST, KillTimer,
    RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SetTimer, SetWindowPos, ShowWindow, WM_DESTROY, WM_LBUTTONUP,
    WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows_core::w;

const SHOW_MS: u32 = 6000;
const WIDTH: i32 = 364;
const PAD: i32 = 16;
const GAP: i32 = 6;
const MARGIN: i32 = 12;

struct Shown {
    hwnd: HWND,
    title: String,
    text: String,
}

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
}

/// Shows `title` over `text`, replacing a notice already on screen.
pub fn show(title: &str, text: &str) {
    close();
    let class = WNDCLASSW {
        style: CS_DROPSHADOW,
        lpfnWndProc: Some(wndproc),
        hInstance: crate::module(),
        lpszClassName: w!("ngosen-notice"),
        ..Default::default()
    };
    // Fails harmlessly when another thread of this process registered it.
    unsafe { RegisterClassW(&class) };
    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("ngosen-notice"),
            w!("Ngó Sen"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(crate::module()),
            None,
        )
    }) else {
        crate::config::log("notice: no window");
        return;
    };
    SHOWN.set(Some(Shown { hwnd, title: title.into(), text: text.into() }));
    let pref = DWMWCP_ROUND;
    let _ = unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&pref as *const windows::Win32::Graphics::Dwm::DWM_WINDOW_CORNER_PREFERENCE).cast(), size_of_val(&pref) as u32)
    };
    // The work area of the screen the user is looking at.
    let monitor = unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    let work = info.rcWork;
    // Onto that screen first, so the window takes its DPI before measuring.
    let _ = unsafe { SetWindowPos(hwnd, None, work.right - 1, work.bottom - 1, 1, 1, SWP_NOACTIVATE) };
    let scale = |v: i32| v * unsafe { GetDpiForWindow(hwnd) }.max(96) as i32 / 96;
    let (w, h) = measure(hwnd, scale, title, text);
    let (x, y) = (work.right - w - scale(MARGIN), work.bottom - h - scale(MARGIN));
    // No timer, no notice: it must not stay on top for good.
    if unsafe { SetTimer(Some(hwnd), 1, SHOW_MS, None) } == 0 {
        close();
        return;
    }
    unsafe {
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// Takes the notice down; also when the service goes away.
pub fn close() {
    if let Some(shown) = SHOWN.take() {
        let _ = unsafe { DestroyWindow(shown.hwnd) };
    }
}

fn fonts(scale: impl Fn(i32) -> i32) -> (HFONT, HFONT) {
    let font = |weight| unsafe {
        CreateFontW(-scale(14), 0, 0, 0, weight as i32, 0, 0, 0, Default::default(), Default::default(), Default::default(), Default::default(), 0, w!("Segoe UI"))
    };
    (font(FW_SEMIBOLD.0), font(FW_NORMAL.0))
}

/// The window's size for the two blocks of text at the window's DPI.
fn measure(hwnd: HWND, scale: impl Fn(i32) -> i32 + Copy, title: &str, text: &str) -> (i32, i32) {
    let dc = unsafe { GetDC(Some(hwnd)) };
    let (bold, normal) = fonts(scale);
    let inner = scale(WIDTH) - 2 * scale(PAD);
    let height = |font: HFONT, s: &str| {
        let old = unsafe { SelectObject(dc, HGDIOBJ(font.0)) };
        let mut r = RECT { left: 0, top: 0, right: inner, bottom: 0 };
        let mut units: Vec<u16> = s.encode_utf16().collect();
        unsafe { DrawTextW(dc, &mut units, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX) };
        unsafe { SelectObject(dc, old) };
        r.bottom
    };
    let h = 2 * scale(PAD) + height(bold, title) + scale(GAP) + height(normal, text);
    unsafe {
        let _ = DeleteObject(HGDIOBJ(bold.0));
        let _ = DeleteObject(HGDIOBJ(normal.0));
        ReleaseDC(Some(hwnd), dc);
    }
    (scale(WIDTH), h)
}

fn light_theme() -> bool {
    let mut value = 1u32;
    let mut size = 4u32;
    let _ = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    value != 0
}

fn paint(hwnd: HWND, dc: HDC) {
    let Some((title, text)) = SHOWN.with_borrow(|s| s.as_ref().map(|s| (s.title.clone(), s.text.clone()))) else { return };
    let scale = |v: i32| v * unsafe { GetDpiForWindow(hwnd) }.max(96) as i32 / 96;
    let light = light_theme();
    let (bg, edge, fg) = if light { (0x00F9F9F9, 0x00D0D0D0, 0x001A1A1A) } else { (0x002B2B2B, 0x00454545, 0x00FFFFFF) };
    let mut whole = RECT::default();
    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut whole) };
    let brush = unsafe { CreateSolidBrush(COLORREF(bg)) };
    unsafe {
        FillRect(dc, &whole, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
        // A thin edge: the fill alone matches many apps' own background.
        let edge = CreateSolidBrush(COLORREF(edge));
        FrameRect(dc, &whole, edge);
        let _ = DeleteObject(HGDIOBJ(edge.0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(fg));
    }
    let (bold, normal) = fonts(scale);
    let mut r = RECT { left: scale(PAD), top: scale(PAD), right: whole.right - scale(PAD), bottom: whole.bottom - scale(PAD) };
    for (font, s) in [(bold, title), (normal, text)] {
        let old = unsafe { SelectObject(dc, HGDIOBJ(font.0)) };
        let mut units: Vec<u16> = s.encode_utf16().collect();
        let mut measured = r;
        unsafe { DrawTextW(dc, &mut units.clone(), &mut measured, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX) };
        unsafe { DrawTextW(dc, &mut units, &mut r, DT_WORDBREAK | DT_NOPREFIX) };
        r.top = measured.bottom + scale(GAP);
        unsafe {
            SelectObject(dc, old);
            let _ = DeleteObject(HGDIOBJ(font.0));
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // A panic must not unwind out of a window procedure into the host.
    let handled = std::panic::catch_unwind(|| match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(hwnd, &mut ps) };
            paint(hwnd, dc);
            let _ = unsafe { EndPaint(hwnd, &ps) };
            true
        }
        WM_TIMER | WM_LBUTTONUP => {
            let _ = unsafe { KillTimer(Some(hwnd), 1) };
            if SHOWN.with_borrow(|s| s.as_ref().is_some_and(|s| s.hwnd == hwnd)) {
                close();
            } else {
                let _ = unsafe { DestroyWindow(hwnd) };
            }
            true
        }
        WM_DESTROY => false,
        _ => false,
    });
    match handled {
        Ok(true) => LRESULT(0),
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}
