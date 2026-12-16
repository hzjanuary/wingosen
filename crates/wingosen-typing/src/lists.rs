//! The core's word lists, built once per process. Building them takes about
//! 40 ms and 7 MiB (measured on Linux), so the service starts it on a thread
//! when it activates and the first key rarely waits. Words the user adds to
//! the dictionary give new lists that share the English and keep lists.

use std::sync::{Mutex, OnceLock, PoisonError};

use ngosen_bamboo::typing::{LetterCase, Lists, convert_text};

// From ngosen/ngosen data/ at the pinned commit; tools/word-lists.sh refreshes them.
const ENGLISH: &str = include_str!("../data/english-common.txt");
const KEEP: &str = include_str!("../data/keep-words.txt");

static BUILT_IN: OnceLock<Lists> = OnceLock::new();

/// The lists with the user's words, the words, and a number that changes
/// with them. None until words are first given.
static EDITED: Mutex<Option<(Lists, Vec<String>, u64)>> = Mutex::new(None);

fn built_in() -> &'static Lists {
    BUILT_IN.get_or_init(|| Lists::new(ENGLISH, KEEP))
}

/// The lists, built now if no thread has finished building them yet.
pub fn lists() -> Lists {
    if let Some((lists, _, _)) = EDITED.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        return lists.clone();
    }
    built_in().clone()
}

/// Changes each time `set_dictionary_words` is given other words: a word
/// typed with older lists is built again.
pub fn lists_generation() -> u64 {
    EDITED.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map_or(0, |(_, _, g)| *g)
}

/// Most words the dictionary takes: a mistaken paste stays cheap to build.
/// The settings window refuses more.
pub const MAX_DICTIONARY_WORDS: usize = 10_000;

/// A word as the dictionary keeps it: trimmed, composed (a pasted `e` plus
/// U+0301 is `é`) and lowercase; None unless it is letters only.
pub fn dictionary_word(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let word = convert_text(raw, "Unicode tổ hợp", "Unicode", LetterCase::Lower, false).unwrap_or_else(|| raw.to_lowercase());
    word.chars().all(char::is_alphabetic).then_some(word)
}

/// The stored words as the dictionary takes them: each through
/// `dictionary_word`, sorted, once each, at most MAX_DICTIONARY_WORDS.
pub fn dictionary_words(stored: &[String]) -> Vec<String> {
    let mut words: Vec<String> = stored.iter().filter_map(|w| dictionary_word(w)).collect();
    words.sort();
    words.dedup();
    words.truncate(MAX_DICTIONARY_WORDS);
    words
}

/// Words the user added to the dictionary (EnableDictionary on), counted
/// as Vietnamese on top of the built-in list. The same words again change
/// nothing.
pub fn set_dictionary_words(words: &[String]) {
    set_dictionary_words_from(|| words.to_vec());
}

/// As `set_dictionary_words`, with the words read under the same lock that
/// publishes them: two threads reloading at once cannot put older words
/// back over newer ones.
pub fn set_dictionary_words_from(read: impl FnOnce() -> Vec<String>) {
    let mut edited = EDITED.lock().unwrap_or_else(PoisonError::into_inner);
    let words = read();
    let words = words.as_slice();
    let (same, generation) = match edited.as_ref() {
        Some((_, old, g)) => (old.as_slice() == words, *g),
        None => (words.is_empty(), 0),
    };
    if same {
        return;
    }
    let lists = if words.is_empty() { built_in().clone() } else { built_in().with_dictionary_edits(&words.join("\n"), "") };
    *edited = Some((lists, words.to_vec(), generation + 1));
}

/// Starts building the lists on a thread of their own.
pub fn preload_lists() {
    if BUILT_IN.get().is_none() {
        let _ = std::thread::Builder::new().name("wingosen-lists".into()).spawn(|| {
            built_in();
        });
    }
}
