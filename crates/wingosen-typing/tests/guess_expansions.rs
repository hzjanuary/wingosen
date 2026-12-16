//! Đoán dấu with the user's macros and the chat abbreviations on, as
//! installed, typed the way the in-place route types: the text before the
//! caret is read before each key, letters go to the app unless they change
//! the word, a word end is written by the service only when it changes the
//! word, and Backspace right after one is tried as `take_back` first.

use std::sync::{Arc, Mutex, PoisonError};

use wingosen_typing::{Fixing, GuessOptions, Store, Word, set_chat_shorthand, set_macros, trailing_word};

/// The macros and the chat abbreviations are set for the whole process:
/// the tests here take turns.
static SETTINGS: Mutex<()> = Mutex::new(());

const TINY: &[u8] = include_bytes!("data/tiny.timsen");

fn store(name: &str) -> Store {
    let dir = std::env::temp_dir().join(format!("wingosen-guess-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Store::open_shared(Arc::new(TINY.to_vec()), &[], dir.join("learned")).unwrap()
}

/// Types `keys` after `doc`; `<` is Backspace.
fn type_in_place(w: &mut Word, doc: &mut String, keys: &str) {
    for ch in keys.chars() {
        w.sync_text(doc);
        if ch == '<' {
            match w.can_take_back().then(|| w.take_back(doc)).flatten() {
                Some((del, insert)) => {
                    let keep: String = doc.chars().take(doc.chars().count() - del).collect();
                    *doc = format!("{keep}{insert}");
                }
                None => {
                    doc.pop();
                }
            }
            continue;
        }
        // As the service: any other key ends what Backspace could take back.
        w.expire_take_back();
        let before = trailing_word(doc).unwrap_or("").to_string();
        let end = ch == ' ' || ch.is_ascii_punctuation();
        w.set_drop_tail(end);
        w.set_gives_back(end);
        let rewrite = if end { w.end_changes(ch) && !before.is_empty() } else { w.would_change(ch) };
        if rewrite {
            let new = w.type_key(ch, &before).to_string();
            doc.truncate(doc.len() - before.len());
            doc.push_str(&new);
        } else {
            doc.push(ch);
        }
    }
}

fn typed(store: Option<&Store>, keys: &str) -> String {
    let mut w = Word::new();
    w.set_guess(store);
    // The tiny test table lacks "Nam": the strongest level and wide fixing
    // read it as a slip ("Này"); the full table keeps it.
    w.set_guess_options(GuessOptions { marks: true, fixing: Fixing::Cautious });
    w.set_wide_fixing(false);
    let mut doc = String::new();
    type_in_place(&mut w, &mut doc, keys);
    doc
}

#[test]
fn a_sentence_is_guessed_with_macros_and_abbreviations_on() {
    let _turn = SETTINGS.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = std::env::temp_dir().join(format!("wingosen-guess-macros-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    set_macros(true, true, vec!["vn\tViệt Nam".to_string()]);
    set_chat_shorthand(true, Some(&dir.join("kept")));
    let s = store("macros");
    assert_eq!(typed(Some(&s), "nha cua toi "), "nha cửa tôi ");
    assert_eq!(typed(None, "nha cua toi Vn "), "nha cua toi Việt Nam ");
    assert_eq!(typed(Some(&s), "nha cua toi Vn "), "nha cửa tôi Việt Nam ");
}

#[test]
fn an_expanded_abbreviation_keeps_the_sentence() {
    let _turn = SETTINGS.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = std::env::temp_dir().join(format!("wingosen-guess-kept-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    set_macros(true, true, vec!["vn\tViệt Nam".to_string()]);
    set_chat_shorthand(true, Some(&dir.join("kept")));
    let s = store("kept");
    // The key after "không " ends what Backspace could take back, not the
    // sentence.
    assert_eq!(typed(Some(&s), "nha ko cua toi "), "nha không cửa tôi ");
    assert_eq!(typed(None, "nha ko cua toi "), "nha không cua toi ");
}

/// Types `keys`; `_` is a Space the service claims but the host refuses to
/// write, so the app types it itself.
fn type_refused(w: &mut Word, doc: &mut String, keys: &str) {
    for ch in keys.chars() {
        if ch == '_' {
            w.sync_text(doc);
            w.expire_take_back();
            w.set_drop_tail(true);
            w.set_gives_back(true);
            assert!(w.end_changes(' '), "the Space expands the abbreviation");
            doc.push(' ');
            continue;
        }
        type_in_place(w, doc, &ch.to_string());
    }
}

#[test]
fn an_abbreviation_taken_back_around_a_refused_space_expands_again() {
    let _turn = SETTINGS.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = std::env::temp_dir().join(format!("wingosen-guess-refused-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    set_macros(true, true, vec!["vn\tViệt Nam".to_string()]);
    let s = store("refused");
    for guess in [None, Some(&s)] {
        set_chat_shorthand(true, Some(&dir.join(format!("kept-{}", guess.is_some()))));
        let mut w = Word::new();
        w.set_guess(guess);
        w.set_guess_options(GuessOptions::MARKS);
        let mut doc = String::new();
        // "ko" taken back, then a Space the field typed as it is, then taken
        // back again: none of it keeps "ko" as typed.
        type_refused(&mut w, &mut doc, "ko < ko_nha ko < ko ");
        assert_eq!(doc, "ko ko nha ko không ", "guess: {}", guess.is_some());
    }
}
