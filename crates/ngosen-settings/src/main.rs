//! Ngó Sen's settings window on Windows. Everything is in the library, so that what needs no
//! Windows can be used elsewhere.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    ngosen_settings::run();
}

#[cfg(not(windows))]
fn main() {}
