//! The small box in a corner of the screen after a switch between Vietnamese
//! and English. It takes no focus, lets clicks through and leaves by itself.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, COLOR_WINDOW, COLOR_WINDOWTEXT, CreateFontW, CreateSolidBrush, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    DeleteObject, DrawTextW, EndPaint, FW_SEMIBOLD, FillRect, FrameRect, GetDC, GetMonitorInfoW, GetSysColor,
    GetTextExtentPoint32W, HDC, HFONT, InvalidateRect, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow,
    PAINTSTRUCT, ReleaseDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DROPSHADOW, CreateWindowExW, DI_NORMAL, DefWindowProcW, DestroyIcon, DrawIconEx, GetClientRect, HWND_TOPMOST,
    KillTimer, LWA_ALPHA, RegisterClassW, SPI_GETHIGHCONTRAST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SetLayeredWindowAttributes, SetTimer, SetWindowPos, SetWindowTextW, ShowWindow, SystemParametersInfoW, WM_PAINT,
    WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows_core::{HSTRING, w};

use crate::state::Corner;
use crate::{icons, sys};

const SHOW_MS: u32 = 2000;
const HEIGHT: i32 = 56;
const ICON: i32 = 32;
const PAD: i32 = 12;
const PAD_END: i32 = 20;
const MARGIN: i32 = 12;

#[derive(Clone, Copy, Default)]
struct Box {
    /// Made at the first notice and kept, hidden between two.
    hwnd: HWND,
    on: bool,
    legacy: bool,
    /// Windows 11 rounds the corners and draws the edge itself.
    rounded: bool,
}

thread_local! {
    static BOX: Cell<Box> = Cell::new(Box::default());
}

/// Shows the state for a moment, on the screen of `near`; a box already there
/// changes in place.
pub fn show(on: bool, legacy: bool, corner: Corner, near: HWND) {
    let mut b = BOX.get();
    if b.hwnd.0.is_null() {
        let Some(hwnd) = create() else {
            sys::log("tray: no window for the switch notice");
            return;
        };
        b.hwnd = hwnd;
        b.rounded = set_attribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32);
    }
    (b.on, b.legacy) = (on, legacy);
    BOX.set(b);
    if b.rounded {
        set_attribute(b.hwnd, DWMWA_BORDER_COLOR, colours().edge.0);
    }
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !unsafe { GetMonitorInfoW(MonitorFromWindow(near, MONITOR_DEFAULTTOPRIMARY), &mut info) }.as_bool() {
        return;
    }
    let work = info.rcWork;
    unsafe {
        let _ = SetWindowTextW(b.hwnd, &HSTRING::from(text(on)));
        // Onto that screen first, so the window takes its scale.
        let _ = SetWindowPos(b.hwnd, None, work.left, work.top, 1, 1, SWP_NOACTIVATE);
    }
    let (w, h) = (scaled(b.hwnd, PAD + ICON + PAD + PAD_END) + text_width(b.hwnd, text(on)), scaled(b.hwnd, HEIGHT));
    let (x, y) = corner.place((work.left, work.top, work.right, work.bottom), (w, h), scaled(b.hwnd, MARGIN));
    unsafe {
        // No timer, no notice: it must not stay on top for good.
        if SetTimer(Some(b.hwnd), 1, SHOW_MS, None) == 0 {
            hide();
            return;
        }
        let _ = InvalidateRect(Some(b.hwnd), None, false);
        let _ = SetWindowPos(b.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    sys::log(&format!("tray: switch notice {} at {x},{y} {w}x{h}", if on { 'V' } else { 'E' }));
}

pub fn hide() {
    let hwnd = BOX.get().hwnd;
    if !hwnd.0.is_null() {
        unsafe {
            let _ = KillTimer(Some(hwnd), 1);
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

fn create() -> Option<HWND> {
    let instance = unsafe { GetModuleHandleW(None) }.ok()?;
    let class = WNDCLASSW {
        style: CS_DROPSHADOW,
        lpfnWndProc: Some(wndproc),
        hInstance: instance.into(),
        lpszClassName: w!("NgoSenSwitchNotice"),
        ..Default::default()
    };
    // Fails harmlessly when a try before this one registered it.
    unsafe { RegisterClassW(&class) };
    let hwnd = unsafe {
        CreateWindowExW(
            // Layered with transparent: the mouse reaches the window below.
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT,
            w!("NgoSenSwitchNotice"),
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
    .ok()?;
    // A layered window shows nothing until told how.
    let _ = unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) };
    Some(hwnd)
}

fn set_attribute(hwnd: HWND, name: DWMWINDOWATTRIBUTE, value: u32) -> bool {
    unsafe { DwmSetWindowAttribute(hwnd, name, (&raw const value).cast(), size_of::<u32>() as u32) }.is_ok()
}

fn text(on: bool) -> &'static str {
    if on { "Tiếng Việt" } else { "Tiếng Anh" }
}

fn scaled(hwnd: HWND, v: i32) -> i32 {
    v * unsafe { GetDpiForWindow(hwnd) }.max(96) as i32 / 96
}

fn font(hwnd: HWND) -> HFONT {
    let (height, weight) = (-scaled(hwnd, 16), FW_SEMIBOLD.0 as i32);
    unsafe {
        CreateFontW(height, 0, 0, 0, weight, 0, 0, 0, Default::default(), Default::default(), Default::default(), Default::default(), 0, w!("Segoe UI"))
    }
}

fn text_width(hwnd: HWND, text: &str) -> i32 {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut size = SIZE::default();
    unsafe {
        let dc = GetDC(Some(hwnd));
        let font = font(hwnd);
        let old = SelectObject(dc, font.into());
        let _ = GetTextExtentPoint32W(dc, &units, &mut size);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        ReleaseDC(Some(hwnd), dc);
    }
    size.cx
}

struct Colours {
    back: COLORREF,
    edge: COLORREF,
    text: COLORREF,
}

/// The settings window's colours, or the user's own in high contrast.
fn colours() -> Colours {
    let mut contrast = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    let read = unsafe {
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, contrast.cbSize, Some((&raw mut contrast).cast()), Default::default())
    };
    if read.is_ok() && contrast.dwFlags.contains(HCF_HIGHCONTRASTON) {
        let text = COLORREF(unsafe { GetSysColor(COLOR_WINDOWTEXT) });
        return Colours { back: COLORREF(unsafe { GetSysColor(COLOR_WINDOW) }), edge: text, text };
    }
    // 0x00BBGGRR
    let (back, edge, text) =
        if sys::light_apps() { (0x00FF_FFFF, 0x00CA_CFC3, 0x001F_2117) } else { (0x0021_241B, 0x0048_4D3D, 0x00ED_F0E9) };
    Colours { back: COLORREF(back), edge: COLORREF(edge), text: COLORREF(text) }
}

fn paint(hwnd: HWND, dc: HDC) {
    let b = BOX.get();
    let c = colours();
    let mut whole = RECT::default();
    let _ = unsafe { GetClientRect(hwnd, &mut whole) };
    let fill = |colour, frame: bool| unsafe {
        let brush = CreateSolidBrush(colour);
        if frame { FrameRect(dc, &whole, brush) } else { FillRect(dc, &whole, brush) };
        let _ = DeleteObject(brush.into());
    };
    fill(c.back, false);
    if !b.rounded {
        fill(c.edge, true);
    }
    let size = scaled(hwnd, ICON);
    let icon = icons::notice_icon(b.on, b.legacy, size);
    let left = scaled(hwnd, PAD);
    if !icon.is_invalid() {
        unsafe {
            let _ = DrawIconEx(dc, left, (whole.bottom - size) / 2, icon, size, size, 0, None, DI_NORMAL);
            let _ = DestroyIcon(icon);
        }
    }
    let mut area = RECT { left: left + size + left, ..whole };
    let mut units: Vec<u16> = text(b.on).encode_utf16().collect();
    unsafe {
        let font = font(hwnd);
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, c.text);
        DrawTextW(dc, &mut units, &mut area, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(hwnd, &mut ps) };
            paint(hwnd, dc);
            let _ = unsafe { EndPaint(hwnd, &ps) };
            LRESULT(0)
        }
        WM_TIMER => {
            hide();
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
