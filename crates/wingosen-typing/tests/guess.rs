//! Đoán dấu typed the way the in-place route types: the text before the
//! caret is read before each key, letters go to the app unless they change
//! the word, a word end is written by the service only when it changes the
//! word, and Backspace right after one is tried as `take_back` first.

use std::sync::Arc;

use wingosen_typing::{Store, Word, trailing_word};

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
        let before = trailing_word(doc).unwrap_or("").to_string();
        let end = ch == ' ' || ch.is_ascii_punctuation();
        w.set_drop_tail(end);
        w.set_gives_back(end);
        let rewrite = if end { !before.is_empty() && w.end_changes(ch) } else { w.would_change(ch) };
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
    let mut doc = String::new();
    type_in_place(&mut w, &mut doc, keys);
    doc
}

#[test]
fn a_sentence_is_guessed_across_words() {
    let s = store("sentence");
    assert_eq!(typed(Some(&s), "nha cua toi "), "nha cửa tôi ");
    // Control: without the store the words stay as typed.
    assert_eq!(typed(None, "nha cua toi "), "nha cua toi ");
}

#[test]
fn backspace_right_after_brings_back_the_word_as_typed() {
    let s = store("undo");
    // The word took marks first, or Backspace would only delete the Space.
    assert_eq!(typed(Some(&s), "nha cua toi "), "nha cửa tôi ");
    assert_eq!(typed(Some(&s), "nha cua toi <"), "nha cửa toi");
    // A word typed on after that ends as typed.
    assert_eq!(typed(Some(&s), "nha cua toi < "), "nha cửa toi ");
    // A later Backspace deletes as usual.
    assert_eq!(typed(Some(&s), "nha cua toi <<"), "nha cửa to");
}

#[test]
fn backspace_inside_a_word_keeps_the_sentence() {
    let s = store("inside");
    assert_eq!(typed(Some(&s), "nha cua toik< "), "nha cửa tôi ");
}

#[test]
fn a_moved_caret_ends_the_sentence() {
    let s = store("moved");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    let mut doc = String::new();
    type_in_place(&mut w, &mut doc, "nha cua ");
    w.moved();
    type_in_place(&mut w, &mut doc, "toi ");
    // Words after a caret move start a new sentence.
    assert_eq!(doc, "nha cửa toi ");
}

#[test]
fn a_store_ready_after_the_first_words_still_guesses() {
    let s = store("late");
    let mut w = Word::new();
    let mut doc = String::new();
    // Typed before the store opened, as the first keys in an app may be.
    type_in_place(&mut w, &mut doc, "aa1 ");
    w.moved();
    doc.clear();
    w.set_guess(Some(&s));
    type_in_place(&mut w, &mut doc, "nha cua toi ");
    assert_eq!(doc, "nha cửa tôi ");
}

#[test]
fn a_word_typed_before_a_caret_move_is_not_restored() {
    let s = store("click");
    for guess in [None, Some(&s)] {
        let mut w = Word::new();
        w.set_guess(guess);
        let mut doc = String::new();
        type_in_place(&mut w, &mut doc, "issue");
        assert_eq!(doc, "isue");
        // A click: the word before the caret was not typed with these keys.
        w.moved();
        type_in_place(&mut w, &mut doc, " ");
        assert_eq!(doc, "isue ", "guess: {}", guess.is_some());
    }
}
