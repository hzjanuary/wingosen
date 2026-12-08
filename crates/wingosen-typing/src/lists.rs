//! The core's word lists, built once per process. Building them takes about
//! 40 ms and 7 MiB (measured on Linux), so the service starts it on a thread
//! when it activates and the first key rarely waits.

use std::sync::OnceLock;

use ngosen_bamboo::typing::Lists;

// From ngosen/ngosen data/ at the pinned commit; tools/word-lists.sh refreshes them.
const ENGLISH: &str = include_str!("../data/english-common.txt");
const KEEP: &str = include_str!("../data/keep-words.txt");

static LISTS: OnceLock<Lists> = OnceLock::new();

/// The lists, built now if no thread has finished building them yet.
pub fn lists() -> &'static Lists {
    LISTS.get_or_init(|| Lists::new(ENGLISH, KEEP))
}

/// Starts building the lists on a thread of their own.
pub fn preload_lists() {
    if LISTS.get().is_none() {
        let _ = std::thread::Builder::new().name("wingosen-lists".into()).spawn(|| {
            lists();
        });
    }
}
