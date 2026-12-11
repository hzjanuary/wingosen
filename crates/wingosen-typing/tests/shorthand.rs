//! The chat abbreviations ("ko" for "không"), typed the way the text
//! service types: `sync` with the field after every edit, and Backspace
//! right after a word end tried as `take_back` first. They are process-wide,
//! so the tests here take turns.

use std::sync::Mutex;

use wingosen_typing::{Word, forget_all, set_chat_shorthand, set_macros, trailing_word};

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
    set_chat_shorthand(true, true, Some(std::path::Path::new("/nonexistent/kept")));
    set_chat_shorthand(true, true, None);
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
    set_chat_shorthand(false, true, None);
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

/// Taken back twice in a row, an abbreviation stays as typed from then on.
fn kept_after_two_take_backs(composition: bool) {
    let _turn = turn();
    let mut w = Word::new();
    let mut doc = String::new();
    type_into(&mut w, &mut doc, "ko < ", composition);
    assert_eq!(doc, "ko ");
    type_into(&mut w, &mut doc, "ko < ", composition);
    assert_eq!(doc, "ko ko ");
    type_into(&mut w, &mut doc, "ko ", composition);
    assert_eq!(doc, "ko ko ko ");
}

#[test]
fn kept_after_two_take_backs_in_place() {
    kept_after_two_take_backs(false);
}

#[test]
fn kept_after_two_take_backs_in_a_composition() {
    kept_after_two_take_backs(true);
}

#[test]
fn an_expansion_kept_starts_the_count_again() {
    let _turn = turn();
    let mut w = Word::new();
    let mut doc = String::new();
    // Taken back once, then kept once: the next take-back is the first again.
    type_into(&mut w, &mut doc, "ko < ko xa ko < ko ", false);
    assert_eq!(doc, "ko không xa ko không ");
}

#[test]
fn kept_after_two_take_backs_through_the_window() {
    let _turn = turn();
    let mut doc = String::new();
    type_through_window(&mut Word::new(), &mut doc, "ko < ko < ko ");
    assert_eq!(doc, "ko ko ko ");
}

#[test]
fn kept_after_two_take_backs_with_the_counts_in_a_file() {
    let _turn = turn();
    let dir = std::env::temp_dir().join(format!("ngosen-shorthand-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("kept-chat-shorthand");
    std::fs::write(&file, "").unwrap();
    set_chat_shorthand(true, true, Some(&file));
    let mut doc = String::new();
    type_through_window(&mut Word::new(), &mut doc, "bme < bme < bme ");
    let counts = std::fs::read_to_string(&file).unwrap();
    set_chat_shorthand(true, true, None);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(doc, "bme bme bme ");
    assert_eq!(counts, "bme\t2\n");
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
fn an_abbreviation_enter_expands_counts_as_kept() {
    let _turn = turn();
    let mut w = Word::new();
    let mut doc = String::new();
    // Taken back once, then kept at Enter: the next take-back is the first.
    type_into(&mut w, &mut doc, "ko < ko\nko < ko ", false);
    assert_eq!(doc, "ko không\nko không ");
}

#[test]
fn an_expansion_left_by_a_focus_change_counts_as_kept() {
    let _turn = turn();
    // Taken back once, then used: the count starts again even when the
    // field loses focus before another key.
    let (mut a, mut doc) = (Word::new(), String::new());
    type_into(&mut a, &mut doc, "ko < ko ", false);
    assert_eq!(doc, "ko không ");
    a.forget_take_back();
    // Another app takes it back once: not twice in a row.
    let (mut b, mut doc) = (Word::new(), String::new());
    type_into(&mut b, &mut doc, "ko < ko ", false);
    assert_eq!(doc, "ko không ");
}

#[test]
fn an_expansion_left_by_a_focus_change_counts_as_kept_through_the_window() {
    let _turn = turn();
    // Scintilla is not synced after the edit, so nothing has held the
    // engine when the focus leaves.
    let (mut a, mut doc) = (Word::new(), String::new());
    type_through_window(&mut a, &mut doc, "ko < ko ");
    assert_eq!(doc, "ko không ");
    a.forget_take_back();
    let (mut b, mut doc) = (Word::new(), String::new());
    type_through_window(&mut b, &mut doc, "ko < ko ");
    assert_eq!(doc, "ko không ");
}

#[test]
fn a_take_back_the_field_refused_is_not_counted() {
    let _turn = turn();
    let (mut w, mut doc) = (Word::new(), String::new());
    type_into(&mut w, &mut doc, "ko ", false);
    assert_eq!(doc, "không ");
    // The host cannot write "ko" back: the Backspace goes to the app.
    assert!(w.take_back(&doc).is_some());
    w.take_back_failed();
    doc.pop();
    w.sync(trailing_word(&doc).unwrap_or(""));
    // One take-back the user saw is not two in a row.
    type_into(&mut w, &mut doc, " ko < ko ", false);
    assert_eq!(doc, "không ko không ");
}

#[test]
fn a_punctuation_expansion_left_by_a_focus_change_counts_as_kept_through_the_window() {
    let _turn = turn();
    let (mut a, mut doc) = (Word::new(), String::new());
    type_through_window(&mut a, &mut doc, "ko < ko,");
    assert_eq!(doc, "ko không,");
    a.forget_take_back();
    let (mut b, mut doc) = (Word::new(), String::new());
    type_through_window(&mut b, &mut doc, "ko < ko ");
    assert_eq!(doc, "ko không ");
}

#[test]
fn a_refused_take_back_of_a_capitalized_expansion_is_not_counted() {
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

#[test]
fn forgetting_drops_counts_that_could_not_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let _turn = turn();
    let dir = std::env::temp_dir().join(format!("ngosen-shorthand-unwritten-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("kept-chat-shorthand");
    std::fs::write(&file, "").unwrap();
    set_chat_shorthand(true, true, Some(&file));
    let mut doc = String::new();
    type_through_window(&mut Word::new(), &mut doc, "bme < ");
    // The second take-back cannot be written: it stays in memory.
    let lock = |file_mode, dir_mode| {
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(file_mode)).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(dir_mode)).unwrap();
    };
    lock(0o444, 0o555);
    type_through_window(&mut Word::new(), &mut doc, "bme < ");
    let unwritten = std::fs::read_to_string(&file).unwrap();
    let kept = typed("bme ");
    lock(0o644, 0o755);
    let forgot = forget_all(&dir.join("learned-diacritics"), &file);
    // An unrelated take-back writes the counts again.
    type_through_window(&mut Word::new(), &mut doc, "ko < ");
    let written = std::fs::read_to_string(&file).unwrap();
    let after = typed("bme ");
    set_chat_shorthand(true, true, None);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(unwritten, "bme\t1\n", "the second take-back was not written");
    assert_eq!(kept, "bme ", "kept as typed after two take-backs");
    assert_eq!(forgot, Ok(()));
    assert!(!written.contains("bme"), "not written back: {written:?}");
    assert_ne!(after, "bme ", "expands again once forgotten");
}
