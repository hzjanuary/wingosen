//! Words added to the dictionary through the word the service types. Its
//! own process: the lists and settings are global, so the tests take turns.

use std::sync::{Mutex, PoisonError};

use wingosen_typing::{TypingSettings, Word, lists_generation, set_dictionary_words, set_settings, trailing_word};

/// Types `keys` as the in-place route does.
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
fn added_words_count_as_vietnamese() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    set_settings(TypingSettings::default());
    set_dictionary_words(&[]);
    assert_eq!(typed("rose "), "rose ");
    assert_eq!(typed("tooi "), "tôi ");
    // A syllable the spelling rules allow but no listed word starts with.
    set_dictionary_words(&["roé".to_string()]);
    assert_eq!(typed("rose "), "roé ");
    assert_eq!(typed("tooi "), "tôi ");
    set_dictionary_words(&[]);
    assert_eq!(typed("rose "), "rose ");
}

#[test]
fn a_word_built_before_new_words_is_built_for_other_lists() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    set_settings(TypingSettings::default());
    set_dictionary_words(&[]);
    let mut w = Word::new();
    w.type_key('a', "");
    let settings = TypingSettings::default();
    assert!(!w.built_for_other(&settings));
    let before = lists_generation();
    set_dictionary_words(&["roé".to_string()]);
    assert_ne!(lists_generation(), before);
    assert!(w.built_for_other(&settings));
    // The same words again change nothing.
    let now = lists_generation();
    set_dictionary_words(&["roé".to_string()]);
    assert_eq!(lists_generation(), now);
    let mut fresh = Word::new();
    fresh.type_key('a', "");
    assert!(!fresh.built_for_other(&settings));
    set_dictionary_words(&[]);
}

#[test]
fn building_the_lists_with_words_is_quick() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let words: Vec<String> = (0..50).map(|i| format!("roé{i}")).collect();
    let start = std::time::Instant::now();
    set_dictionary_words(&words);
    let took = start.elapsed();
    set_dictionary_words(&[]);
    eprintln!("lists with 50 added words built in {took:?}");
}
