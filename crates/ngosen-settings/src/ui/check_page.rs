//! The page that checks the machine, and what helps to report a problem.
use super::*;
use crate::{checks, machine};
use std::process::Command;

/// Reads the machine again, for the page to show.
pub fn read() {
    let (checks, (line, there)) = (checks::all(), checks::log_folder());
    with(|a| {
        a.state.checks = checks;
        (a.state.log_folder, a.state.has_log_folder) = (line, there);
    });
}

pub fn recheck(hwnd: HWND) {
    read();
    refresh(hwnd);
    // The focus stays on the button: this makes the new summary heard.
    if let Some((title, help)) = with(|a| machine::summary(&a.state.checks)) {
        access::announce(hwnd, &format!("{title}. {help}"));
    }
}

/// The page while Windows changes its keyboard list, which can take long.
fn fixing(hwnd: HWND, on: bool) {
    with(|a| a.state.fixing = on);
    if on {
        // The pressed button is off now.
        focus(hwnd, push("recheck"), with(|a| a.ring) == Some(true));
        unsafe { SetTimer(hwnd, TIMER_FIX, 30_000, None) };
    } else {
        unsafe { KillTimer(hwnd, TIMER_FIX) };
        read();
        refresh(hwnd);
    }
}

pub fn slow(hwnd: HWND) {
    unsafe { KillTimer(hwnd, TIMER_FIX) };
    message(hwnd, "Windows làm lâu hơn thường lệ, hãy đợi thêm.", false);
}

pub fn add(hwnd: HWND) {
    fixing(hwnd, true);
    lists::work(hwnd, checks::add_keyboard, |hwnd, done| {
        fixing(hwnd, false);
        let said = if done {
            "Đã thêm lại Ngó Sen vào danh sách bàn phím."
        } else {
            "Không thêm được. Chạy lại bộ cài Ngó Sen để thêm."
        };
        message(hwnd, said, false);
    });
}

pub fn remove(hwnd: HWND) {
    // Looked at again: the page may have been open for a while.
    read();
    let tips: Vec<String> =
        with(|a| a.state.checks.iter().flat_map(|c| c.removable.clone()).collect()).unwrap_or_default();
    if tips.is_empty() {
        return refresh(hwnd);
    }
    fixing(hwnd, true);
    let back = machine::comes_back(&tips);
    lists::work(
        hwnd,
        move || checks::remove_keyboards(&tips),
        move |hwnd, done| {
            fixing(hwnd, false);
            let said = match (done, back) {
                (true, true) => "Đã gỡ bàn phím thừa. Nếu gỡ cài đặt Ngó Sen, Windows sẽ có lại bàn phím này.",
                (true, false) => "Đã gỡ bàn phím thừa.",
                _ => "Không gỡ được. Gỡ trong Cài đặt của Windows, phần Ngôn ngữ (Time & language).",
            };
            message(hwnd, said, false);
        },
    );
}

pub fn log(hwnd: HWND, on: bool) {
    // Only when the switch really turns logging on: a page left open after logging started elsewhere
    // keeps that log.
    if on && store::get(&User, "Log") == "0" {
        checks::fresh_log();
    }
    change(hwnd, "Log", if on { "2" } else { "0" });
}

/// The background program gathers every app's log and shows the file; with none running, the copy
/// started here does it and exits.
pub fn save_log(hwnd: HWND) {
    if sys::beside("ngosen-tray.exe").is_none_or(|exe| Command::new(exe).arg("--save-log").spawn().is_err()) {
        message(
            hwnd,
            "Không lưu được nhật ký gõ: không chạy được chương trình nền của Ngó Sen. Hãy cài lại Ngó Sen.",
            false,
        );
    }
}

pub fn open_folder(hwnd: HWND) {
    let explorer = sys::windows_folder().join("explorer.exe");
    if Command::new(explorer).arg(sys::data_file("")).spawn().is_err() {
        message(hwnd, "Không mở được thư mục nhật ký.", false);
    }
}

pub fn copy_report(hwnd: HWND) {
    let said = if sys::set_clipboard_text(hwnd, &checks::report()) {
        "Đã chép thông tin máy. Dán vào tin nhắn gửi Ngó Sen."
    } else {
        "Không chép được: một app khác đang giữ bộ nhớ tạm. Bấm lại sau giây lát."
    };
    message(hwnd, said, false);
}
