//! Ngó Sen's settings window on plain Windows calls: drawn here, with Windows' own text fields. It
//! edits HKCU\Software\NgoSen through the table settings/keys.tsv, which the input method follows too.
//!
//! What needs no Windows (the table, the words, the colours) is tested on Linux.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod apps;
mod backup;
mod chat;
mod json;
mod keys;
mod linux_backup;
mod machine;
mod macros;
mod mine;
mod pages;
mod savings;
mod store;
#[allow(dead_code)]
mod switching;
mod theme;
mod update;
mod words;

#[cfg(windows)]
mod checks;
#[cfg(windows)]
mod commands;
#[cfg(windows)]
mod dll;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
mod sys;
#[cfg(windows)]
mod tsf;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match commands::run(&args) {
        Some(done) => std::process::exit(if done { 0 } else { 1 }),
        None => ui::open(args.first().is_some_and(|a| a == "--check")),
    }
}

#[cfg(not(windows))]
fn main() {}
