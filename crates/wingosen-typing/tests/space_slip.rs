//! A key typed on the wrong side of a Space, moved back to its word, typed
//! the way the in-place route types: the text before the caret is read
//! before each key, letters go to the app unless they change the word, and
//! an edit that reaches before the word (`Word::take_reach`) replaces that
//! text too.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use std::sync::Mutex;

use wingosen_typing::{Fixing, GuessOptions, Store, Word, set_chat_shorthand, trailing_word};

/// Chat abbreviations are process-wide: the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

/// The full diacritics table: the moves weigh words the tiny test table
/// lacks. Read from the core's checkout in Cargo's git cache.
fn table() -> Arc<Vec<u8>> {
    static TABLE: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            let home = std::env::var_os("CARGO_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cargo")))
                .expect("CARGO_HOME or HOME");
            let checkouts = home.join("git").join("checkouts");
            let found = std::fs::read_dir(&checkouts)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|d| d.file_name().to_string_lossy().starts_with("ngosen-"))
                .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
                .filter(|d| d.file_name().to_string_lossy().starts_with(&CORE_REV[..7]))
                .map(|d| d.path().join("data").join("diacritics.timsen"))
                .find(|p| p.exists())
                .unwrap_or_else(|| panic!("diacritics.timsen of core {CORE_REV} not under {}", checkouts.display()));
            Arc::new(std::fs::read(found).unwrap())
        })
        .clone()
}

/// The core commit Cargo.toml pins.
const CORE_REV: &str = "04ed33f3481a";

fn store(name: &str) -> Store {
    let dir = std::env::temp_dir().join(format!("wingosen-slip-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Store::open_shared(table(), &[], dir.join("learned")).unwrap()
}

/// Types `keys` after `doc`; `<` is Backspace. With `fails`, the host
/// cannot write an edit that reaches before the word.
fn type_in_place(w: &mut Word, doc: &mut String, keys: &str, fails: bool) {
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
        w.expire_take_back();
        let before = trailing_word(doc).unwrap_or("").to_string();
        let end = ch == ' ' || ch.is_ascii_punctuation();
        w.set_drop_tail(end);
        w.set_gives_back(end);
        let rewrite = if end { w.end_changes(ch) && !before.is_empty() } else { w.would_change(ch) };
        if !rewrite {
            doc.push(ch);
            continue;
        }
        let new = w.type_key(ch, &before).to_string();
        let reach = w.take_reach();
        if reach > 0 && fails {
            // The host keeps the key's own result: the word as typed.
            w.field_edit_failed();
            doc.push(ch);
            continue;
        }
        let keep = doc.chars().count() - before.chars().count() - reach;
        *doc = format!("{}{new}", doc.chars().take(keep).collect::<String>());
    }
}

fn typed_with(options: GuessOptions, moves: bool, fails: bool, keys: &str) -> String {
    typed_full(options, moves, fails, false, keys)
}

fn typed_full(options: GuessOptions, moves: bool, fails: bool, chat: bool, keys: &str) -> String {
    let _turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    set_chat_shorthand(chat, None);
    let s = store(&format!("{}{moves}{fails}", keys.len()));
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(options);
    w.set_moves(moves);
    let mut doc = String::new();
    type_in_place(&mut w, &mut doc, keys, fails);
    doc
}

fn typed(keys: &str) -> String {
    typed_with(GuessOptions::default(), true, false, keys)
}

#[test]
fn a_hook_after_the_space_goes_back_once_the_next_word_ends() {
    assert_eq!(typed("nguoif wddi "), "người đi ");
}

#[test]
fn a_tone_key_after_the_space_goes_back_at_once() {
    assert_eq!(typed("truowc s"), "trước ");
    assert_eq!(typed("truowc sddi "), "trước đi ");
}

#[test]
fn a_key_that_starts_a_word_is_shared_with_the_word_left_wrong() {
    assert_eq!(typed("truowc sao "), "trước sao ");
}

#[test]
fn backspace_right_after_a_move_puts_the_words_back() {
    assert_eq!(typed("truowc s<"), "truowc s");
    // `w` goes back at once too.
    assert_eq!(typed("nguoif w<"), "nguoif w");
    // A key typed before the Space moves on once the next word ends; the
    // core puts back the next word only, as its own tests show.
    assert_eq!(typed("lamfv ieecj "), "làm việc ");
    assert_eq!(typed("lamfv ieecj <"), "làm v ieecj ");
    // Put back once, the words stay as typed.
    assert_eq!(typed("truowc s<ddi "), "truowc sddi ");
}

#[test]
fn words_typed_without_marks_stay() {
    assert_eq!(typed("biet sao "), "biet sao ");
}

#[test]
fn nothing_moves_with_fixing_off() {
    let off = GuessOptions { fixing: Fixing::Off, ..GuessOptions::default() };
    assert_eq!(typed_with(off, true, false, "truowc sddi "), "truowc sddi ");
}

#[test]
fn nothing_moves_where_the_host_cannot_write_before_the_word() {
    assert_eq!(typed_with(GuessOptions::default(), false, false, "truowc sddi "), "truowc sddi ");
    assert_eq!(typed_with(GuessOptions::default(), false, false, "nguoif wddi "), "nguoif wddi ");
}

#[test]
fn a_move_the_field_did_not_take_waits_for_the_next_word() {
    // The core hears the edit was dropped: the key stays with the next word
    // until it ends, then the wait mode moves it.
    assert_eq!(typed_with(GuessOptions::default(), true, true, "truowc s"), "truowc s");
    assert_eq!(typed_with(GuessOptions::default(), true, true, "truowc sddi"), "truowc sddi");
}


#[test]
fn with_chat_abbreviations_on_a_key_one_may_start_waits_for_the_word() {
    // Chat abbreviations are on by default on Windows. The core moves no key
    // at once that may start one (`sx` is `sản xuất`): `s` and `c` wait for
    // the next word to end, while `w` starts none and goes back at once.
    let chat = |keys| typed_full(GuessOptions::default(), true, false, true, keys);
    assert_eq!(chat("truowc s"), "truowc s");
    assert_eq!(chat("truowc sddi "), "trước đi ");
    assert_eq!(chat("vieej c"), "vieej c");
    assert_eq!(chat("nguoif w"), "người ");
    assert_eq!(chat("nguoif w<"), "nguoif w");
}
