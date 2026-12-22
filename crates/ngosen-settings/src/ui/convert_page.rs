//! Chuyển mã: converts pasted text through the installed input method, so the page and the key for
//! converting in an app give the same result.
use super::*;
use crate::dll::{self, Problem};

/// Converts what the first box holds with the saved settings.
pub fn run() {
    let Some((source, was, result)) =
        with(|a| (a.field_text("source"), a.state.text("result").to_string(), a.field("result")))
    else {
        return;
    };
    let (text, status) = if source.is_empty() {
        (String::new(), "Kết quả hiện ngay khi dán hoặc gõ.".into())
    } else {
        match dll::convert(&source) {
            Ok(text) => (text, format!("{} ký tự.", words::count(words::letters(&source)))),
            Err(why) => {
                let why = match why {
                    Problem::NotInstalled => "Chưa thấy Ngó Sen được cài trên máy này nên chưa chuyển mã được.",
                    Problem::OldBuild => {
                        "Bộ gõ đang cài là bản cũ, chưa chuyển mã được. Cài bản mới rồi mở lại cửa sổ này."
                    }
                    _ => "Không chuyển được đoạn này.",
                };
                (String::new(), why.into())
            }
        }
    };
    if let Some(h) = result.filter(|_| text != was) {
        unsafe { SetWindowTextW(h, wide(&text).as_ptr()) };
    }
    with(|a| {
        a.state.texts.insert("source", source);
        a.state.texts.insert("result", text);
        a.state.convert_status = status;
    });
}

/// A new text for the first box, with the caret at its end. Windows does not tell the window of it.
fn set_source(hwnd: HWND, text: &str) {
    let Some(h) = with(|a| a.field("source")).flatten() else { return };
    unsafe { SetWindowTextW(h, wide(&with_breaks(text)).as_ptr()) };
    run();
    focus(hwnd, Act { kind: Kind::Edit, id: "source", row: 0 }, false);
    unsafe {
        let end = GetWindowTextLengthW(h);
        SendMessageW(h, EM_SETSEL, end as usize, end as isize);
        SendMessageW(h, EM_SCROLLCARET, 0, 0);
    }
}

/// Windows' field breaks a line only at both characters.
fn with_breaks(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// Pasted text whose lines end in one character. True when it was dealt with here.
pub fn paste_lines(hwnd: HWND, field: HWND) -> bool {
    let Some(text) = sys::clipboard_text(hwnd) else { return false };
    let whole = with_breaks(&text);
    if whole != text {
        unsafe { SendMessageW(field, EM_REPLACESEL, 1, wide(&whole).as_ptr() as isize) };
    }
    whole != text
}

pub fn paste(hwnd: HWND) {
    match sys::clipboard_text(hwnd) {
        Some(text) => set_source(hwnd, &text),
        None => message(
            hwnd,
            "Không dán được: trong clipboard không có chữ, hoặc app khác đang giữ nó. Thử lại sau giây lát.",
            false,
        ),
    }
}

pub fn clear(hwnd: HWND) {
    set_source(hwnd, "");
}

pub fn copy(hwnd: HWND) {
    let text = with(|a| a.state.text("result").to_string()).unwrap_or_default();
    let said = if sys::set_clipboard_text(hwnd, &text) {
        "Đã chép kết quả."
    } else {
        "Không chép được: app khác đang giữ clipboard. Thử lại sau giây lát."
    };
    message(hwnd, said, false);
}

/// One change, so Undo puts both boxes back.
pub fn swap(hwnd: HWND) {
    let Some((from, to)) = with(|a| (a.state.value("ConvertFrom"), a.state.value("ConvertTo"))) else { return };
    let saved = in_turn(|| store::save(&mut User, &[("ConvertFrom", to), ("ConvertTo", from)]));
    show_saved(hwnd, saved, "Đã lưu “Bảng mã”.", "Không lưu được “Bảng mã”: Windows không cho ghi cài đặt.");
}
