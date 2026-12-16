//! Ngo Sen's background program. It shows whether Ngo Sen or another
//! keyboard is in use (V/E in the notification area; a click switches),
//! moves Windows 10 off its extra "Vietnamese - US keyboard" entry back to
//! Ngo Sen, and warns when another Vietnamese input method starts.
//!
//! It runs all day, so it keeps to one thread, a hidden window and timers:
//! no polling faster than every ten seconds, no COM object kept between uses.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod methods;
mod rivals;
mod state;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod icons;
#[cfg(windows)]
mod profiles;
#[cfg(windows)]
mod savelog;
#[cfg(windows)]
mod sys;

#[cfg(windows)]
fn main() {
    app::main();
}

#[cfg(not(windows))]
fn main() {}
