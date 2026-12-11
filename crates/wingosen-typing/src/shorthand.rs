//! The chat abbreviations the core ships ("ko" for "không"). One set per
//! process, so every field counts the ones the user takes back in the same
//! file, which the settings window also reads and changes.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use ngosen_bamboo::typing::ChatShorthand;

struct Shared {
    on: bool,
    /// Whether taking an abbreviation back counts toward keeping it.
    learn: bool,
    path: Option<PathBuf>,
    open: Option<ChatShorthand>,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared { on: false, learn: true, path: None, open: None });

/// Whether `ChatShorthand` (a DWORD, unset meaning on, as on Linux) turns
/// the chat abbreviations on.
pub fn chat_shorthand_on(value: Option<u32>) -> bool {
    value != Some(0)
}

/// Takes up the switch, whether taking abbreviations back is counted
/// (`learn`, the learning switch), and the file that keeps the counts (None:
/// memory only). The file is opened once per path: the core reads it again
/// by itself when another program changes it. The folder is the installer's:
/// one a packaged app made would be its own copy.
/// Whether the counts file may be made when missing: not from a packaged
/// app, whose file would be its own copy. Without it the counts stay in
/// memory until another program makes the file. Set before the first open.
static CREATES_FILE: AtomicBool = AtomicBool::new(true);

pub fn set_shorthand_file_created(on: bool) {
    CREATES_FILE.store(on, Ordering::Release);
}

pub fn set_chat_shorthand(on: bool, learn: bool, path: Option<&Path>) {
    let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
    let new_path = shared.path.as_deref() != path;
    if new_path {
        shared.path = path.map(Path::to_path_buf);
        shared.open = None;
    }
    if shared.learn != learn || new_path {
        shared.learn = learn;
        if let Some(open) = &shared.open {
            open.set_learning(learn);
        }
    }
    if on && shared.open.is_none() {
        let open = ChatShorthand::open(path);
        open.set_creating_dir(false);
        open.set_creating_file(CREATES_FILE.load(Ordering::Acquire));
        open.set_learning(learn);
        shared.open = Some(open);
    } else if shared.on == on && !new_path {
        return;
    }
    shared.on = on;
    crate::macros::bump();
}

pub(crate) fn current() -> Option<ChatShorthand> {
    let shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
    if shared.on { shared.open.clone() } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings window lists the abbreviations from the copy in data/;
    /// it must be the table the core expands.
    #[test]
    fn the_copied_table_is_the_one_the_core_expands() {
        let mut copied: Vec<(String, String)> = include_str!("../data/chat-shorthand.tsv")
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(k, t)| (k.to_string(), t.to_string()))
            .collect();
        copied.sort();
        let mut core: Vec<(String, String)> =
            ChatShorthand::open(None).list().into_iter().map(|(k, t, _)| (k, t)).collect();
        core.sort();
        assert!(!core.is_empty());
        assert_eq!(copied, core);
    }
}
