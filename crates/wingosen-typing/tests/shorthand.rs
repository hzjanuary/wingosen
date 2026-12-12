//! The chat abbreviations ("ko" for "không"), typed the way the text
//! service types: `sync` with the field after every edit, and Backspace
//! right after a word end tried as `take_back` first. They are process-wide,
//! so the tests here take turns.

use std::sync::Mutex;

use wingosen_typing::{Word, set_chat_shorthand, set_macros, trailing_word};

static TURN: Mutex<()> = Mutex::new(());

/// Types `keys` after `doc`; `<` is Backspace, `\n` is Enter on a route
/// that gives back, rewritten before the app types the line break. With
/// `composition`, the word is reset at each word end, as when a composition
/// ends, instead of synced.
fn type_into(w: &mut Word, doc: &mut String, keys: &str, composition: bool) {
    for ch in keys.chars() {
        if ch == '\n' {
            enter(w, doc, true);
            continue;
        }
        if ch == '<' {
            if let Some((del, insert)) = w.take_back(doc) {
                let keep: String = doc.chars().take(doc.chars().count() - del).collect();
                *doc = format!("{keep}{insert}");
            } else {
                doc.pop();
            }
            w.sync(trailing_word(doc).unwrap_or(""));
            continue;
        }
        let before = trailing_word(doc).unwrap_or("").to_string();
        let end = ch == ' ' || ch.is_ascii_punctuation();
        w.set_gives_back(end);
        let rewrite = if end { w.end_changes(ch) } else { w.would_change(ch) };
        if rewrite {
            let new = w.type_key(ch, &before).to_string();
            doc.truncate(doc.len() - before.len());
            doc.push_str(&new);
        } else {
            doc.push(ch);
        }
        if end && composition {
            w.reset();
        } else {
            w.sync(trailing_word(doc).unwrap_or(""));
        }
    }
}

/// Enter after `doc`, as the in-place route takes it.
fn enter(w: &mut Word, doc: &mut String, gives_back: bool) {
    let before = trailing_word(doc).unwrap_or("").to_string();
    w.set_gives_back(gives_back);
    if w.line_end_changes() {
        let new = w.type_line_end(&before).to_string();
        doc.truncate(doc.len() - before.len());
        doc.push_str(&new);
    }
    doc.push('\n');
    w.sync(trailing_word(doc).unwrap_or(""));
}

/// Types `keys` the way Scintilla is typed through its window: the whole
/// text before the caret is read before each key and after each edit.
fn type_through_window(w: &mut Word, doc: &mut String, keys: &str) {
    for ch in keys.chars() {
        w.sync_text(doc);
        if ch == '<' {
            if let Some((del, insert)) = w.take_back(doc) {
                let keep: String = doc.chars().take(doc.chars().count() - del).collect();
                *doc = format!("{keep}{insert}");
            } else {
                doc.pop();
            }
            continue;
        }
        let before = trailing_word(doc).unwrap_or("").to_string();
        let end = ch == ' ' || ch.is_ascii_punctuation();
        w.set_drop_tail(end);
        w.set_gives_back(end);
        // The service previews the word end before it types it.
        let rewrite = if end { w.end_changes(ch) && !w.end_word(ch).is_empty() } else { w.would_change(ch) };
        if rewrite {
            w.sync_text(doc);
            let new = w.type_key(ch, &before).to_string();
            doc.truncate(doc.len() - before.len());
            doc.push_str(&new);
            // As the service does once the window has the word end.
            if end && !w.can_take_back() {
                w.reset();
            }
        } else {
            doc.push(ch);
        }
    }
}

fn typed(keys: &str) -> String {
    let mut doc = String::new();
    type_into(&mut Word::new(), &mut doc, keys, false);
    doc
}

fn turn() -> std::sync::MutexGuard<'static, ()> {
    let turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    set_macros(true, true, Vec::new());
    // A new path opens a new set, with nothing counted yet.
    set_chat_shorthand(true, Some(std::path::Path::new("/nonexistent/kept")));
    set_chat_shorthand(true, None);
    turn
}

#[test]
fn an_abbreviation_expands_when_on() {
    let _turn = turn();
    assert_eq!(typed("ko "), "không ");
    assert_eq!(typed("Ko "), "Không ");
    // Shouting stays as typed, as on Linux.
    assert_eq!(typed("KO "), "KO ");
    assert_eq!(typed("ko,"), "không,");
    set_chat_shorthand(false, None);
    assert_eq!(typed("ko "), "ko ");
}

#[test]
fn a_users_macro_wins_over_an_abbreviation() {
    let _turn = turn();
    set_macros(true, true, vec!["ko\tkhoan".to_string()]);
    assert_eq!(typed("ko "), "khoan ");
}

#[test]
fn backspace_right_after_brings_the_abbreviation_back() {
    let _turn = turn();
    assert_eq!(typed("ko <"), "ko");
    assert_eq!(typed("ko < "), "ko ");
}

/// Backspace gives an abbreviation back each time, and never keeps it as
/// typed: that is the user's choice in the settings window.
fn taking_back_never_keeps(composition: bool) {
    let _turn = turn();
    let mut w = Word::new();
    let mut doc = String::new();
    type_into(&mut w, &mut doc, "ko < ko < ko < ", composition);
    assert_eq!(doc, "ko ko ko ");
    type_into(&mut w, &mut doc, "ko ", composition);
    assert_eq!(doc, "ko ko ko không ");
}

#[test]
fn taking_back_never_keeps_in_place() {
    taking_back_never_keeps(false);
}

#[test]
fn taking_back_never_keeps_in_a_composition() {
    taking_back_never_keeps(true);
}

#[test]
fn taking_back_never_keeps_through_the_window() {
    let _turn = turn();
    let mut doc = String::new();
    type_through_window(&mut Word::new(), &mut doc, "ko < ko < ko ");
    assert_eq!(doc, "ko ko không ");
}

/// The settings window keeps a key as typed with a `key<TAB>2` line; taking
/// back writes nothing.
#[test]
fn a_key_kept_in_the_file_stays_as_typed() {
    let _turn = turn();
    let dir = std::env::temp_dir().join(format!("ngosen-shorthand-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("kept-chat-shorthand");
    std::fs::write(&file, "").unwrap();
    set_chat_shorthand(true, Some(&file));
    let before = typed("bme ");
    let mut taken = String::new();
    type_through_window(&mut Word::new(), &mut taken, "bme < bme < ");
    let after_take_backs = std::fs::read_to_string(&file).unwrap();
    // Each change reopens the set: the core also notices a changed file by
    // itself, but only after a moment.
    let reopen = || {
        set_chat_shorthand(true, None);
        set_chat_shorthand(true, Some(&file));
    };
    std::fs::write(&file, "bme\t2\n").unwrap();
    reopen();
    let kept = typed("bme ");
    let other = typed("ko ");
    std::fs::write(&file, "").unwrap();
    reopen();
    let expanded_again = typed("bme ");
    set_chat_shorthand(true, None);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(before, "bố mẹ ");
    assert_eq!(taken, "bme bme ");
    assert_eq!(after_take_backs, "", "a take-back writes nothing");
    assert_eq!(kept, "bme ");
    assert_eq!(other, "không ");
    assert_eq!(expanded_again, "bố mẹ ");
}

#[test]
fn no_abbreviation_where_backspace_cannot_take_it_back() {
    let _turn = turn();
    // A terminal, or an app typed into with keys: the host never says
    // Backspace gives the word back.
    let mut w = Word::new();
    let mut doc = String::new();
    for ch in "ko ".chars() {
        let before = trailing_word(&doc).unwrap_or("").to_string();
        let end = ch == ' ';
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
    assert_eq!(doc, "ko ");
    // The user's own macros still expand there.
    set_macros(true, true, vec!["ko\tkhoan".to_string()]);
    let mut w = Word::new();
    w.sync("ko");
    assert_eq!(w.type_key(' ', "ko"), "khoan ");
}

#[test]
fn enter_expands_an_abbreviation_where_space_would() {
    let _turn = turn();
    assert_eq!(typed("ko\n"), "không\n");
    assert_eq!(typed("Ko\nko "), "Không\nkhông ");
    // Enter cannot be taken back: Backspace right after deletes the line break.
    assert_eq!(typed("ko\n<"), "không");
    // Where Backspace could not take it back, "ko" stays; macros still expand.
    let mut w = Word::new();
    let mut doc = String::new();
    type_into(&mut w, &mut doc, "ko", false);
    enter(&mut w, &mut doc, false);
    assert_eq!(doc, "ko\n");
    set_macros(true, true, vec!["ko\tkhoan".to_string()]);
    let mut w = Word::new();
    let mut doc = String::new();
    type_into(&mut w, &mut doc, "ko", false);
    enter(&mut w, &mut doc, false);
    assert_eq!(doc, "khoan\n");
}

#[test]
fn a_take_back_the_field_refused_leaves_the_expansion() {
    let _turn = turn();
    let (mut w, mut doc) = (Word::new(), String::new());
    type_into(&mut w, &mut doc, "ko ", false);
    assert_eq!(doc, "không ");
    // The host cannot write "ko" back: the Backspace goes to the app.
    assert!(w.take_back(&doc).is_some());
    w.take_back_failed();
    doc.pop();
    w.sync(trailing_word(&doc).unwrap_or(""));
    type_into(&mut w, &mut doc, " ko < ko ", false);
    assert_eq!(doc, "không ko không ");
}

#[test]
fn a_refused_take_back_leaves_a_capitalized_expansion() {
    let _turn = turn();
    let (mut w, mut doc) = (Word::new(), String::new());
    type_into(&mut w, &mut doc, "tq ", false);
    assert_eq!(doc, "Trung Quốc ");
    assert!(w.take_back(&doc).is_some());
    w.take_back_failed();
    doc.pop();
    w.sync(trailing_word(&doc).unwrap_or(""));
    type_into(&mut w, &mut doc, " tq < tq ", false);
    assert_eq!(doc, "Trung Quốc tq Trung Quốc ");
}

#[test]
fn abbreviations_stay_inside_addresses_and_identifiers() {
    let _turn = turn();
    assert_eq!(typed("ae@x "), "ae@x ");
    assert_eq!(typed("ko_x "), "ko_x ");
    assert_eq!(typed("ko/x "), "ko/x ");
    assert_eq!(typed("_ko_ "), "_ko_ ");
    assert_eq!(typed("[b]ko[/b] "), "[b]ko[/b] ");
    // At the ends of a chat sentence they still expand.
    assert_eq!(typed("ko? "), "không? ");
    assert_eq!(typed("(ko) "), "(không) ");
}

#[test]
fn a_users_macro_still_expands_at_any_punctuation() {
    let _turn = turn();
    set_macros(true, true, vec!["vn\tViệt Nam".to_string()]);
    assert_eq!(typed("vn@"), "việt nam@");
}

#[test]
fn no_abbreviation_in_a_private_field() {
    let _turn = turn();
    let mut w = Word::new();
    w.set_private(true);
    let mut doc = String::new();
    type_into(&mut w, &mut doc, "ko ", false);
    assert_eq!(doc, "ko ");
    w.set_private(false);
    doc.clear();
    type_into(&mut w, &mut doc, "ko ", false);
    assert_eq!(doc, "không ");
}


/// A take-back the field refused leaves the user's choices in the file: the
/// core counts nothing, so there is nothing to put back.
#[test]
fn a_refused_take_back_leaves_a_key_kept_meanwhile() {
    let _turn = turn();
    let dir = std::env::temp_dir().join(format!("ngosen-shorthand-refused-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("kept-chat-shorthand");
    std::fs::write(&file, "").unwrap();
    set_chat_shorthand(true, Some(&file));
    let (mut w, mut doc) = (Word::new(), String::new());
    type_into(&mut w, &mut doc, "ko ", false);
    // Kept from the settings window before the host answers.
    std::fs::write(&file, "ko\t2\n").unwrap();
    assert!(w.take_back(&doc).is_some());
    w.take_back_failed();
    let after = std::fs::read_to_string(&file).unwrap();
    set_chat_shorthand(true, None);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(doc, "không ");
    assert_eq!(after, "ko\t2\n");
}
