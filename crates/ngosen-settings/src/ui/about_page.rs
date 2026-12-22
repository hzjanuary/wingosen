//! Giới thiệu: the version, a newer release, and the ways to reach us.
use super::*;
use crate::registry::{machine_value, user_value};
use crate::{dll, update};

const WEBSITE: &str = "https://ngosen.github.io/";
/// The Ngó Sen page's Messenger, as in the Linux window.
const MESSENGER: &str = "https://m.me/61595753582618";
/// The choice of issue forms.
const ISSUES: &str = "https://github.com/ngosen/wingosen/issues/new/choose";

pub fn read() {
    let (version, stamp) = dll::version();
    let day = stamp.and_then(|s| sys::local_day(&s)).map_or(String::new(), |d| format!(" · bản dựng {d}"));
    // An administrator can turn the check off for every user.
    let off = machine_value(r"SOFTWARE\NgoSen", "UpdateCheck").and_then(|v| v.as_dword()) == Some(0);
    let latest = user_value(r"Software\NgoSen", "UpdateLatest").and_then(|v| v.as_text());
    with(|a| {
        a.state.update = latest.and_then(|l| update::newer(&l, &version));
        a.state.version = format!("Phiên bản {version}{day}");
        a.state.update_off = off;
    });
}

pub fn open(hwnd: HWND, id: &str) {
    let url = match id {
        "website" => WEBSITE.to_string(),
        "messenger" => MESSENGER.into(),
        "github" => ISSUES.into(),
        _ => match with(|a| a.state.update).flatten() {
            Some(v) => update::page(v),
            None => return,
        },
    };
    if !sys::open_url(hwnd, &url) {
        message(hwnd, &format!("Không mở được {url}."), false);
    }
}
