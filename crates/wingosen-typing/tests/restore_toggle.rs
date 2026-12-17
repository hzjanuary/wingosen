//! AutoNonVnRestore through the word the service types. Its own process:
//! the typing settings are global, so the tests take turns.

use std::sync::{Mutex, PoisonError};

use wingosen_typing::{TypingSettings, Word, set_settings, trailing_word};

/// Types `keys` as the in-place route does: a word end previewed first,
/// a letter asked about first, the field synced after each key.
fn typed(keys: &str) -> String {
    let mut w = Word::new();
    let mut doc = String::new();
    for ch in keys.chars() {
        let before = trailing_word(&doc).unwrap_or("").to_string();
        let end = w.is_word_end(ch);
        w.set_gives_back(end);
        let rewrite = if end { w.end_changes(ch) } else { w.would_change(ch) };
        if rewrite {
            let new = w.type_key(ch, &before).to_string();
            doc.truncate(doc.len() - before.len());
            doc.push_str(&new);
        } else {
            doc.push(ch);
        }
        w.sync(trailing_word(&doc).unwrap_or(""));
    }
    doc
}

static TURN: Mutex<()> = Mutex::new(());

#[test]
fn restore_on_gives_back_the_keys_of_words_that_are_not_vietnamese() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    set_settings(TypingSettings::default());
    for keys in ["rose ", "windows "] {
        assert_eq!(typed(keys), keys);
    }
    assert_eq!(typed("tieengs "), "tiếng ");
}

#[test]
fn restore_off_keeps_the_marks_the_keys_made() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    set_settings(TypingSettings { restore_non_vietnamese: false, ..TypingSettings::default() });
    let rose = typed("rose ");
    let windows = typed("windows ");
    set_settings(TypingSettings::default());
    assert_ne!(rose, "rose ", "rose came back as typed");
    assert_ne!(windows, "windows ", "windows came back as typed");
    eprintln!("restore off: rose -> {rose:?}, windows -> {windows:?}");
    set_settings(TypingSettings { restore_non_vietnamese: false, ..TypingSettings::default() });
    let viet = typed("tieengs ");
    set_settings(TypingSettings::default());
    assert_eq!(viet, "tiếng ");
}
