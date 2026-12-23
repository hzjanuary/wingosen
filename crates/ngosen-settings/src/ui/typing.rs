//! Whether Ngó Sen types Vietnamese now, as the tray icon shows it. The tray program knows the state
//! and does the switching: this asks it, by messages between the two windows.
use super::*;
use crate::pages::{Id, SWITCH_STYLE, VIETNAMESE};
use crate::sys::tray_window;

// These must match crates/ngosen-tray/src/app.rs.
const ASK: u32 = WM_APP + 0x103;
pub const STATE: u32 = WM_APP + 0x104;
const SET: u32 = WM_APP + 0x105;

const SOON: u32 = 500;
const LATER: u32 = 2000;

#[derive(Default)]
pub struct Typing {
    /// The page with the switch is on screen.
    shown: bool,
    /// Answers are taken: also for a while after leaving the page, as a switch may still fail.
    listening: bool,
    /// A question or a switch has no answer yet.
    waiting: bool,
    unanswered: u32,
    on: bool,
}

/// Follows the page on screen.
pub fn follow(hwnd: HWND, shown: bool) {
    let was = with(|a| std::mem::replace(&mut a.typing.shown, shown)).unwrap_or(false);
    if shown {
        with(|a| {
            a.typing.listening = true;
            if !was {
                a.typing.unanswered = 0;
            }
        });
        unsafe { KillTimer(hwnd, TIMER_LEAVE) };
        ask(hwnd);
    } else if was {
        unsafe {
            KillTimer(hwnd, TIMER_ASK);
            KillTimer(hwnd, TIMER_SETTLE);
            SetTimer(hwnd, TIMER_LEAVE, 10_000, None);
        }
    }
}

/// Lets the tray program's answer through: this window may have been opened by an elevated program,
/// and the tray always runs with the user's rights.
pub fn allow(hwnd: HWND) {
    unsafe { ChangeWindowMessageFilterEx(hwnd, STATE, MSGFLT_ALLOW, null_mut()) };
}

/// Asks again: the tray program may have been closed or started since.
pub fn refresh_state(hwnd: HWND) {
    if with(|a| a.typing.shown) == Some(true) {
        ask(hwnd);
    }
}

pub fn switch(hwnd: HWND, to: bool) {
    // Not what was told before this.
    unsafe { KillTimer(hwnd, TIMER_SETTLE) };
    with(|a| a.state.vietnamese = Some(to));
    unsafe { PostMessageW(tray_window(), SET, to as usize, hwnd as isize) };
    wait(hwnd);
}

fn ask(hwnd: HWND) {
    let tray = tray_window();
    if !tray.is_null() {
        unsafe { PostMessageW(tray, ASK, hwnd as usize, 0) };
    }
    wait(hwnd);
}

// Until it answers: it may be starting along with this window.
fn wait(hwnd: HWND) {
    with(|a| a.typing.waiting = true);
    unsafe { SetTimer(hwnd, TIMER_ASK, SOON, None) };
}

/// The tray program's answer, and why a switch asked for here failed (0: it did not).
pub fn told(hwnd: HWND, on: bool, failed: isize) {
    let shown = with(|a| {
        let t = &mut a.typing;
        (t.waiting, t.unanswered, t.on) = (false, 0, on);
        t.listening.then_some(t.shown)
    });
    let Some(Some(shown)) = shown else { return };
    unsafe {
        KillTimer(hwnd, TIMER_SETTLE);
        // Still now and then: the program may be closed while this shows.
        if shown {
            SetTimer(hwnd, TIMER_ASK, LATER, None);
        }
        // An app still switching reports its old keyboard for a moment. A failure is final: the tray
        // program has waited already.
        if failed == 0 {
            SetTimer(hwnd, TIMER_SETTLE, 150, None);
            return;
        }
    }
    show(hwnd, Some(on));
    let text = match (failed, on) {
        (2, _) => "Chưa chuyển được bàn phím. Hãy bấm lại công tắc.",
        (_, true) => {
            "Chưa tắt được: không chuyển được sang tiếng Anh. Nếu chưa có tiếng Anh, thêm trong Cài đặt Windows, mục Thời gian & ngôn ngữ."
        }
        _ => "Không bật được: Windows không cho chuyển sang Ngó Sen. Xem trang Kiểm tra máy.",
    };
    // Not an error of a saved setting: without its Undo.
    message(hwnd, text, false);
}

pub fn timer(hwnd: HWND, id: usize) {
    match id {
        TIMER_ASK => {
            let gone = with(|a| {
                let t = &mut a.typing;
                // Only a question left without an answer.
                if t.waiting {
                    t.unanswered += 1;
                }
                t.unanswered >= 2
            });
            if gone == Some(true) {
                show(hwnd, None);
            }
            ask(hwnd);
        }
        TIMER_SETTLE => {
            unsafe { KillTimer(hwnd, id) };
            let on = with(|a| a.typing.on);
            show(hwnd, on);
        }
        _ => {
            unsafe { KillTimer(hwnd, id) };
            with(|a| a.typing.listening = false);
        }
    }
}

fn show(hwnd: HWND, on: Option<bool>) {
    let Some(was) = with(|a| std::mem::replace(&mut a.state.vietnamese, on)) else { return };
    if was == on {
        return;
    }
    refresh(hwnd);
    if let (Some(was), Some(on)) = (was, on)
        && was != on
    {
        access::toggled(hwnd, Act { kind: Kind::Toggle, id: VIETNAMESE, row: 0 }, was);
    }
}

/// Where the keyboard is listed and Windows' key that switches, read again.
pub fn read_switching() {
    let (style, key) = crate::checks::switching();
    with(|a| (a.state.style, a.state.switch_key) = (style, key));
}

/// A pick in one of the two boxes. Windows can take long over its keyboard list, so that goes aside.
pub fn pick_switching(hwnd: HWND, id: Id, row: usize) {
    use crate::switching::{Key, Style};
    read_switching();
    let Some((Some(now), key)) = with(|a| (a.state.style, a.state.switch_key)) else {
        return refresh(hwnd);
    };
    let (to, key) = if id == SWITCH_STYLE {
        (Style::ALL.get(row).copied().filter(|s| *s != now), key)
    } else {
        (None, Key::ALL.get(row).copied().unwrap_or(key))
    };
    if to.is_none() && with(|a| a.state.switch_key) == Some(key) {
        return refresh(hwnd);
    }
    with(|a| a.state.fixing = true);
    refresh(hwnd);
    crate::ui::lists::work(
        hwnd,
        move || crate::checks::set_switching(now, to, key),
        move |hwnd, done| {
            with(|a| a.state.fixing = false);
            read_switching();
            let said = match (done, to) {
                (false, _) => "Không đổi được. Thử lại, hoặc chạy lại bộ cài Ngó Sen.".to_string(),
                (true, Some(Style::English)) => "Đã đổi sang kiểu cũ. App đang mở cần mở lại.".to_string(),
                (true, Some(Style::Windows)) => "Đã đổi về kiểu theo Windows. App đang mở cần mở lại.".to_string(),
                (true, None) if key == Key::None => "Đã bỏ phím đổi. Win+Space vẫn đổi được.".to_string(),
                (true, None) => format!("Phím chuyển Anh/Việt giờ là {}.", key.name()),
            };
            message(hwnd, &said, false);
        },
    );
}
