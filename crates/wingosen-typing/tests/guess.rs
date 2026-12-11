//! Đoán dấu typed the way the in-place route types: the text before the
//! caret is read before each key, letters go to the app unless they change
//! the word, a word end is written by the service only when it changes the
//! word, and Backspace right after one is tried as `take_back` first.

use std::sync::Arc;

use wingosen_typing::{Fixing, GuessOptions, Store, Word, trailing_word};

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
        // As the service: every word end is peeked, even with no word open.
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
    typed_with(store, GuessOptions::MARKS, keys)
}

fn typed_with(store: Option<&Store>, options: GuessOptions, keys: &str) -> String {
    let mut w = Word::new();
    w.set_guess(store);
    w.set_guess_options(options);
    let mut doc = String::new();
    type_in_place(&mut w, &mut doc, keys);
    doc
}

#[test]
fn with_marks_off_mistyped_words_are_still_fixed() {
    let s = store("fix-only");
    // The defaults, as on Linux: no marks added, cautious fixing.
    let fix = GuessOptions::default();
    assert_eq!(typed_with(Some(&s), fix, "xem phmi "), "xem phim ");
    assert_eq!(typed_with(Some(&s), fix, "nha cua tio "), "nha cua toi ");
    assert_eq!(typed_with(Some(&s), fix, "nha cua toi "), "nha cua toi ");
    // Control: with fixing off as well, nothing changes.
    let none = GuessOptions { marks: false, fixing: Fixing::Off };
    assert!(!none.any());
    assert_eq!(typed_with(Some(&s), none, "xem phmi "), "xem phmi ");
}

#[test]
fn with_fixing_off_marks_are_still_added() {
    let s = store("marks-only");
    let marks = GuessOptions { marks: true, fixing: Fixing::Off };
    assert_eq!(typed_with(Some(&s), marks, "nha cua toi "), "nha cửa tôi ");
    assert_eq!(typed_with(Some(&s), marks, "xem phmi "), "xem phmi ");
}

#[test]
fn a_new_fixing_level_needs_a_reload_mid_sentence() {
    let s = store("level");
    let off = GuessOptions { marks: true, fixing: Fixing::Off };
    let typed = |reload: bool| {
        let mut w = Word::new();
        w.set_guess(Some(&s));
        w.set_guess_options(GuessOptions::MARKS);
        let mut doc = String::new();
        type_in_place(&mut w, &mut doc, "nha cua ");
        w.set_guess_options(off);
        if reload {
            w.reload();
        }
        type_in_place(&mut w, &mut doc, "tio ");
        doc
    };
    // The engine keeps the level the sentence started with: turned off after
    // "nha cua ", fixing still applies to "tio".
    assert_eq!(typed(false), "nha cửa tôi ");
    // So the service reloads the word when the level changes.
    assert!(typed(true).ends_with(" tio "), "{}", typed(true));
}

#[test]
fn new_options_reach_the_next_sentence() {
    let s = store("options");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    let mut doc = String::new();
    type_in_place(&mut w, &mut doc, "nha cua toi. ");
    w.set_guess_options(GuessOptions::MARKS);
    type_in_place(&mut w, &mut doc, "nha cua toi ");
    assert_eq!(doc, "nha cua toi. nha cửa tôi ");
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
    w.set_guess_options(GuessOptions::MARKS);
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
    w.set_guess_options(GuessOptions::MARKS);
    type_in_place(&mut w, &mut doc, "nha cua toi ");
    assert_eq!(doc, "nha cửa tôi ");
}

#[test]
fn a_word_typed_before_a_caret_move_is_not_restored() {
    let s = store("click");
    for guess in [None, Some(&s)] {
        let mut w = Word::new();
        w.set_guess(guess);
        w.set_guess_options(GuessOptions::MARKS);
        let mut doc = String::new();
        type_in_place(&mut w, &mut doc, "issue");
        assert_eq!(doc, "isue");
        // A click: the word before the caret was not typed with these keys.
        w.moved();
        type_in_place(&mut w, &mut doc, " ");
        assert_eq!(doc, "isue ", "guess: {}", guess.is_some());
    }
}

#[test]
fn a_second_space_keeps_the_sentence() {
    let s = store("spaces");
    assert_eq!(typed(Some(&s), "nha  cua toi "), "nha  cửa tôi ");
    assert_eq!(typed(Some(&s), "nha cua  toi "), "nha cửa  tôi ");
}

#[test]
fn backspace_erasing_a_one_letter_word_keeps_the_sentence() {
    let s = store("one-letter");
    assert_eq!(typed(Some(&s), "nha z<cua toi "), "nha cửa tôi ");
    // Control: a longer word erased letter by letter keeps it too.
    assert_eq!(typed(Some(&s), "nha zz<<cua toi "), "nha cửa tôi ");
}

#[test]
fn backspace_inside_a_word_keeps_its_keys_for_the_lock_key() {
    let s = store("lock");
    for guess in [None, Some(&s)] {
        let mut w = Word::new();
        w.set_guess(guess);
        w.set_guess_options(GuessOptions::MARKS);
        let mut doc = String::new();
        type_in_place(&mut w, &mut doc, "tieengsk<");
        assert_eq!(doc, "tiếng", "guess: {}", guess.is_some());
        w.sync_text(&doc);
        // The first tap keeps the word as shown, the second shows its keys.
        assert_eq!(w.tap_lock(), None);
        let (del, insert) = w.tap_lock().expect("the lock key shows the keys");
        let keep: String = doc.chars().take(doc.chars().count() - del).collect();
        assert_eq!(format!("{keep}{insert}"), "tieengs", "guess: {}", guess.is_some());
    }
}

#[test]
fn a_word_end_that_may_not_write_keeps_the_word_and_the_sentence() {
    let s = store("no-write");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    let mut doc = String::new();
    type_in_place(&mut w, &mut doc, "nha cua");
    // Shift+Space, or a Space queued behind an edit: left to the app.
    w.set_guess_writes(false);
    type_in_place(&mut w, &mut doc, " ");
    assert_eq!(doc, "nha cua ");
    w.set_guess_writes(true);
    type_in_place(&mut w, &mut doc, "toi ");
    assert_eq!(doc, "nha cua tôi ");
}

#[test]
fn the_lock_key_works_on_a_word_brought_back_as_typed() {
    let s = store("undo-lock");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    let mut doc = String::new();
    type_in_place(&mut w, &mut doc, "nha cua toi <f");
    assert_eq!(doc, "nha cửa tòi");
    w.sync_text(&doc);
    assert_eq!(w.tap_lock(), None);
    let (del, insert) = w.tap_lock().expect("the lock key shows the keys");
    let keep: String = doc.chars().take(doc.chars().count() - del).collect();
    assert_eq!(format!("{keep}{insert}"), "nha cửa toif");
}

/// Types `keys` the way the composition route types in a field that shows
/// no committed text (Chromium): each word in its own composition, its end
/// key written with it, nothing read back from the field. `<` is Backspace
/// after a word end.
fn type_composed(w: &mut Word, keys: &str) -> String {
    type_composed_reading(w, keys, false)
}

/// As `type_composed`; with `reads` the field reports its text after each
/// edit outside a composition, as other composition hosts do.
fn type_composed_reading(w: &mut Word, keys: &str, reads: bool) -> String {
    let mut out = String::new();
    let mut open = false;
    for ch in keys.chars() {
        if reads && !open {
            w.sync_text(&out);
        }
        if ch == '<' {
            assert!(!open, "Backspace inside a composition is not typed here");
            match w.can_take_back().then(|| w.take_back(&out)).flatten() {
                Some((del, insert)) => {
                    let keep: String = out.chars().take(out.chars().count() - del).collect();
                    out = format!("{keep}{insert}");
                    // The word comes back in a composition.
                    open = true;
                }
                None => {
                    out.pop();
                    w.moved();
                }
            }
            continue;
        }
        if ch == '\n' {
            assert!(!open, "Enter inside a composition is not typed here");
            // A key that types no text: the caret may have moved.
            w.moved();
            out.push(ch);
            continue;
        }
        if ch == ' ' || ch.is_ascii_punctuation() {
            if !open {
                // Typed by the app between compositions.
                w.app_typed_end(ch);
                out.push(ch);
                continue;
            }
            w.expire_take_back();
            w.set_drop_tail(ch == ' ');
            w.set_gives_back(true);
            w.set_guess_writes(true);
            let shown = w.shown().to_string();
            let ended = w.end_word(ch);
            w.type_key(ch, &shown);
            if ch != ' ' {
                // Only a Space's dropped keys are taken back.
                w.forget_dropped();
            }
            let keep: String = out.chars().take(out.chars().count() - shown.chars().count()).collect();
            out = format!("{keep}{ended}");
            // The composition ends with the word.
            w.reset_word();
            open = false;
            continue;
        }
        if !open && !ch.is_alphabetic() && !w.composes_with(ch) {
            // A key the engine does not take goes to the app.
            w.app_typed_end(ch);
            out.push(ch);
            continue;
        }
        if !open {
            // A composition starts at the caret after the word end.
            w.reset_word();
            open = true;
        }
        w.expire_take_back();
        let shown = w.shown().to_string();
        let new = w.type_key(ch, &shown).to_string();
        let keep: String = out.chars().take(out.chars().count() - shown.chars().count()).collect();
        out = format!("{keep}{new}");
    }
    out
}

#[test]
fn a_sentence_is_guessed_word_by_word_in_compositions() {
    let s = store("composed");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    assert_eq!(type_composed(&mut w, "nha cua toi "), "nha cửa tôi ");
    // Control: without the store the words stay as typed.
    let mut w = Word::new();
    assert_eq!(type_composed(&mut w, "nha cua toi "), "nha cua toi ");
    // A reset between words (a click, a caret key) ends the sentence.
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    assert_eq!(type_composed(&mut w, "nha "), "nha ");
    w.reset();
    assert_eq!(type_composed(&mut w, "cua toi "), "cua tôi ");
}

#[test]
fn a_mark_the_app_typed_between_compositions_ends_the_sentence() {
    let s = store("composed-mark");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    assert_eq!(type_composed(&mut w, "nha . cua toi "), "nha . cua tôi ");
}

#[test]
fn backspace_after_punctuation_takes_a_composed_guess_back() {
    let s = store("composed-comma");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    assert_eq!(type_composed(&mut w, "nha cua,"), "nha cửa,");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    assert_eq!(type_composed(&mut w, "nha cua,<"), "nha cua");
}

#[test]
fn enter_writes_a_guess_only_where_allowed() {
    let s = store("enter-writes");
    for writes in [true, false] {
        let mut w = Word::new();
        w.set_guess(Some(&s));
        w.set_guess_options(GuessOptions::MARKS);
        let mut doc = String::new();
        type_in_place(&mut w, &mut doc, "nha cua");
        w.set_guess_writes(writes);
        w.sync_text(&doc);
        let ended = w.end_line();
        assert_eq!(ended, if writes { "cửa" } else { "cua" }, "writes: {writes}");
    }
}

#[test]
fn a_digit_the_app_typed_between_compositions_ends_the_sentence() {
    let s = store("composed-digit");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    assert_eq!(type_composed(&mut w, "nha 1 cua toi "), "nha 1 cua tôi ");
}

#[test]
fn a_second_space_keeps_the_sentence_where_the_field_reads_back() {
    let s = store("composed-reads");
    for reads in [false, true] {
        let mut w = Word::new();
        w.set_guess(Some(&s));
        w.set_guess_options(GuessOptions::MARKS);
        assert_eq!(type_composed_reading(&mut w, "nha  cua toi ", reads), "nha  cửa tôi ", "reads: {reads}");
    }
}

#[test]
fn enter_the_app_typed_between_compositions_ends_the_sentence() {
    let s = store("composed-enter");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    assert_eq!(type_composed(&mut w, "nha \ncua toi "), "nha \ncua tôi ");
}

#[test]
fn a_read_after_an_app_typed_space_keeps_the_sentence() {
    // As in VS Code: the words typed in compositions were never read, so
    // the first read after the app's Space shows text the word did not
    // track. The Space right before the caret is enough.
    let s = store("composed-first-read");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    let mut out = type_composed(&mut w, "nha ");
    w.app_typed_end(' ');
    out.push(' ');
    w.sync_text(&format!("xy {out}"));
    out.push_str(&type_composed(&mut w, "cua toi "));
    assert_eq!(out, "nha  cửa tôi ");
    // Control: a read that does not end with that Space ends the sentence.
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    let mut out = type_composed(&mut w, "nha ");
    w.app_typed_end(' ');
    out.push(' ');
    w.sync_text(&format!("{out}."));
    out.push_str(&type_composed(&mut w, "cua toi "));
    assert_eq!(out, "nha  cua tôi ");
}

#[test]
fn a_late_read_after_an_app_typed_space_keeps_the_sentence() {
    // The app may report the text before it shows the Space it typed.
    let s = store("composed-late-read");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(GuessOptions::MARKS);
    let mut out = type_composed(&mut w, "nha ");
    w.app_typed_end(' ');
    w.sync_text(&out);
    out.push(' ');
    w.sync_text(&out);
    out.push_str(&type_composed(&mut w, "cua toi "));
    assert_eq!(out, "nha  cửa tôi ");
}
