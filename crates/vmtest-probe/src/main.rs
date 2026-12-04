//! Runs inside the Windows test VM and records, on one clock (QPC, in µs):
//! every key the system sees (low-level hook, with the injected flag), and
//! every screen frame that changes a band of the screen (DXGI desktop
//! duplication, timed by the frame's present time).
//!
//! Driven by files so the host can talk to it through the guest agent:
//! the host writes `<dir>\cmd.txt` as "<seq> <command>", the probe answers in
//! `<dir>\ack-<seq>.txt`. Commands:
//!   band <x> <y> <w> <h>   region to watch, in desktop pixels
//!   start                  clear the record; the current band is state 0
//!   dump <name>            stop, write <name>.tsv and one <name>-<state>.bmp per state
//!   bbox                   bounding box of the pixels that differ between state 0 and the last state
//!   info                   capture method and frame count
//!   quit

// No console window: it would take the keyboard focus from the app under test.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    win::main();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("probe runs on Windows only");
    std::process::exit(2);
}
