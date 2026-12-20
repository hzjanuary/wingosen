//! A key typed on the wrong side of a Space, moved back to its word, typed
//! the way the in-place route types: the text before the caret is read
//! before each key, letters go to the app unless they change the word, and
//! an edit that reaches before the word (`Word::take_reach`) replaces that
//! text too.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use std::sync::Mutex;

use wingosen_typing::{Fixing, GuessOptions, Store, Word, set_chat_shorthand, set_dictionary_words, trailing_word};

/// The level these tests were written for, with no wide fixing: they check
/// how keys move across a Space, which the default (the strongest level,
/// with wide fixing) changes in places (`wide_fixing_around_moves`). The
/// helpers turn wide fixing on at the strongest level only.
const CAUTIOUS: GuessOptions = GuessOptions { marks: false, fixing: Fixing::Cautious };

/// Chat abbreviations are process-wide: the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

/// So are the dictionary words: a test that sets them holds this first.
static DICTIONARY: Mutex<()> = Mutex::new(());

/// The full diacritics table: the moves weigh words the tiny test table
/// lacks. Read from the core's checkout in Cargo's git cache.
fn table() -> Arc<Vec<u8>> {
    static TABLE: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            // As Cargo finds its home: CARGO_HOME, else `.cargo` in the
            // user's home (USERPROFILE on Windows).
            let home = std::env::var_os("CARGO_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("HOME")
                        .or_else(|| std::env::var_os("USERPROFILE"))
                        .map(|h| PathBuf::from(h).join(".cargo"))
                })
                .expect("CARGO_HOME, HOME or USERPROFILE");
            let checkouts = home.join("git").join("checkouts");
            let found = std::fs::read_dir(&checkouts)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|d| d.file_name().to_string_lossy().starts_with("ngosen-"))
                .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
                .filter(|d| d.file_name().to_string_lossy().starts_with(&core_rev()[..7]))
                .map(|d| d.path().join("data").join("diacritics.timsen"))
                .find(|p| p.exists())
                .unwrap_or_else(|| panic!("diacritics.timsen of core {} not under {}", core_rev(), checkouts.display()));
            Arc::new(std::fs::read(found).unwrap())
        })
        .clone()
}

/// The core commit Cargo.toml pins, read from it so a bump cannot leave
/// the tests on an older checkout.
fn core_rev() -> &'static str {
    let manifest = include_str!("../Cargo.toml");
    let line = manifest.lines().find(|l| l.starts_with("ngosen-bamboo")).expect("ngosen-bamboo in Cargo.toml");
    let rev = line.split("rev = \"").nth(1).and_then(|r| r.split('"').next()).expect("a rev for ngosen-bamboo");
    assert!(rev.len() >= 7, "rev too short: {rev}");
    rev
}

fn store(name: &str) -> Store {
    let dir = std::env::temp_dir().join(format!("wingosen-slip-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Store::open_shared(table(), &[], dir.join("learned")).unwrap()
}

/// Types `keys` after `doc`; `<` is Backspace, `^` Shift+Space. The first
/// `fails` edits that reach before the word the host cannot write.
fn type_in_place(w: &mut Word, doc: &mut String, keys: &str, mut fails: usize) {
    for key in keys.chars() {
        w.sync_text(doc);
        if key == '<' {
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
        let shifted = key == '^';
        let ch = if shifted { ' ' } else { key };
        w.expire_take_back();
        let before = trailing_word(doc).unwrap_or("").to_string();
        let end = ch == ' ' || ch.is_ascii_punctuation();
        // As the service: a letter is claimed when it changes the word; the
        // word before the caret is empty, not missing, after a Space.
        let rewrite = if end {
            w.set_drop_tail(!shifted);
            w.set_gives_back(!shifted);
            w.set_guess_writes(!shifted);
            w.end_changes(ch) && !before.is_empty()
        } else {
            w.would_change(ch)
        };
        if !rewrite {
            doc.push(ch);
            continue;
        }
        let new = w.type_key(ch, &before).to_string();
        let reach = w.take_reach();
        if reach > 0 && fails > 0 {
            // The host keeps the key's own result: the word as typed.
            fails -= 1;
            w.field_edit_failed();
            doc.push(ch);
            continue;
        }
        let keep = doc.chars().count() - before.chars().count() - reach;
        *doc = format!("{}{new}", doc.chars().take(keep).collect::<String>());
    }
}

fn typed_with(options: GuessOptions, moves: bool, fails: usize, keys: &str) -> String {
    typed_full(options, moves, fails, false, keys)
}

fn typed_full(options: GuessOptions, moves: bool, fails: usize, chat: bool, keys: &str) -> String {
    let _turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    set_chat_shorthand(chat, None);
    let s = store(&format!("p{}{moves}{fails}", keys.len()));
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(options);
    // Strong keeps Word's own default (wide fixing on), so the default is
    // what these tests check; below Strong wide fixing is off, as before.
    if options.fixing != Fixing::Strong {
        w.set_wide_fixing(false);
    }
    w.set_moves(moves, moves);
    let mut doc = String::new();
    type_in_place(&mut w, &mut doc, keys, fails);
    doc
}

/// Types `keys` after `doc` the way a composition route that gives back
/// (Chromium) does: each word is composed, a word end commits it as
/// `end_word` leaves it, and a key moved back across the Space before it is
/// written over the text before the caret once the composition commits.
/// `<` right after a word end is Backspace there, `|` a click. With `fails`, the field
/// drops that second edit.
fn type_composed(w: &mut Word, doc: &mut String, keys: &str, fails: bool) {
    type_composed_reading(w, doc, keys, fails, false);
}

/// As `type_composed`; with `reads`, the field's text is read after each
/// word end, as Word's full store reports it (`OnEndEdit`), and `!` is its
/// AutoCorrect giving the first word a capital, unseen until then.
fn type_composed_reading(w: &mut Word, doc: &mut String, keys: &str, fails: bool, reads: bool) {
    for ch in keys.chars() {
        if ch == '!' {
            let mut chars = doc.chars();
            *doc = chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default();
            continue;
        }
        if ch == '|' {
            // A click while the composition is open: it keeps its word.
            w.forget_lead();
            continue;
        }
        if ch == '<' {
            match w.can_take_back().then(|| w.take_back(doc)).flatten() {
                Some((del, insert)) => {
                    // The service closes the composition it writes this in.
                    assert_eq!(w.shown(), "", "a move put back at a word end leaves no word open");
                    let keep: String = doc.chars().take(doc.chars().count() - del).collect();
                    *doc = format!("{keep}{insert}");
                }
                None => {
                    doc.pop();
                    w.moved();
                }
            }
            continue;
        }
        w.expire_take_back();
        let shown = w.shown().to_string();
        let keep = doc.chars().count() - shown.chars().count();
        let kept: String = doc.chars().take(keep).collect();
        let end = ch == ' ' || ch.is_ascii_punctuation();
        if !end {
            let new = w.type_key(ch, &shown).to_string();
            assert_eq!(w.take_reach(), 0, "no move at once in a composition");
            *doc = format!("{kept}{new}");
            continue;
        }
        w.set_drop_tail(true);
        w.set_gives_back(true);
        w.set_guess_writes(true);
        // Word: the service peeks before the edit, to keep the clipboard.
        let predicted = reads && {
            w.end_word(ch);
            w.end_moves_back()
        };
        let ended = w.end_word(ch);
        assert!(!reads || predicted == w.end_moves_back(), "the peek before the edit says what it does");
        // The composition holds the word only: a move is written after it.
        let plain = if w.end_moves_back() { w.end_without_move().to_string() } else { format!("{shown}{ch}") };
        let text = if w.end_moves_back() { plain.clone() } else { ended };
        *doc = format!("{kept}{text}");
        let whole = w.type_key(ch, &shown).to_string();
        let reach = w.take_reach();
        w.reset_word();
        if reach == 0 {
            if reads {
                w.set_caret_stayed(STAYED.with(std::cell::Cell::get));
                w.sync_text(doc);
            }
            continue;
        }
        assert_eq!(text, plain);
        // What the service checks against the text read back.
        let replaced = w.take_replaced();
        assert_eq!(replaced.chars().count(), reach + plain.chars().count());
        assert!(doc.ends_with(&replaced), "the field ends with what the move replaces");
        if fails {
            w.field_edit_failed();
            continue;
        }
        let keep = doc.chars().count() - plain.chars().count() - reach;
        *doc = format!("{}{whole}", doc.chars().take(keep).collect::<String>());
    }
}

fn composed(moves: bool, fails: bool, keys: &str) -> String {
    let _turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    set_chat_shorthand(false, None);
    let s = store(&format!("c{}{moves}{fails}", keys.len()));
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(CAUTIOUS);
    w.set_wide_fixing(false);
    // At once needs a write after any key: a composition gets none.
    w.set_moves(moves, false);
    let mut doc = String::new();
    type_composed(&mut w, &mut doc, keys, fails);
    doc
}

fn typed(keys: &str) -> String {
    typed_with(CAUTIOUS, true, 0, keys)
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
    // A key typed before the Space moves on once the next word ends; put
    // back, it stays dropped as the stray key it was, as the core's tests show.
    assert_eq!(typed("lamfv ieecj "), "làm việc ");
    assert_eq!(typed("lamfv ieecj <"), "làm ieecj ");
    // Put back once, the words stay as typed.
    assert_eq!(typed("truowc s<ddi "), "truowc sddi ");
}

#[test]
fn words_typed_without_marks_stay() {
    assert_eq!(typed("biet sao "), "biet sao ");
}

#[test]
fn nothing_moves_with_fixing_off() {
    let off = GuessOptions { fixing: Fixing::Off, ..CAUTIOUS };
    assert_eq!(typed_with(off, true, 0, "truowc sddi "), "truowc sddi ");
}

#[test]
fn nothing_moves_where_the_host_cannot_write_before_the_word() {
    assert_eq!(typed_with(CAUTIOUS, false, 0, "truowc sddi "), "truowc sddi ");
    assert_eq!(typed_with(CAUTIOUS, false, 0, "nguoif wddi "), "nguoif wddi ");
}

#[test]
fn a_move_the_field_did_not_take_waits_for_the_next_word() {
    // The core hears the edit was dropped and keeps the key with the next
    // word: once that word ends, the wait mode moves it.
    let fails = |n, keys| typed_with(CAUTIOUS, true, n, keys);
    assert_eq!(fails(1, "truowc s"), "truowc s");
    assert_eq!(fails(usize::MAX, "truowc sddi"), "truowc sddi");
    assert_eq!(fails(1, "truowc sddi "), "trước đi ");
}

#[test]
fn a_key_after_shift_space_is_kept() {
    // Shift+Space may be a command: nothing writes over the word before it,
    // and the key after it is typed as it is.
    assert_eq!(typed("nguoif^w"), "nguoif w");
    assert_eq!(typed("truowc^s"), "truowc s");
    // Nor does a move cross it once the next word ends.
    let off = |keys| typed_with(CAUTIOUS, false, 0, keys);
    assert_eq!(typed("nguoif^wddi "), off("nguoif^wddi "));
    assert_eq!(typed("truowc^sddi "), off("truowc^sddi "));
    // Past the word after it, keys move again.
    assert_eq!(typed("nguoif^ddi truowc s"), "nguoif đi trước ");
}

#[test]
fn with_chat_abbreviations_on_a_key_one_may_start_waits_for_the_word() {
    // Chat abbreviations are on by default on Windows. The core moves no key
    // at once that may start one (`sx` is `sản xuất`): `s` and `c` wait for
    // the next word to end, while `w` starts none and goes back at once.
    let chat = |keys| typed_full(CAUTIOUS, true, 0, true, keys);
    assert_eq!(chat("truowc s"), "truowc s");
    assert_eq!(chat("truowc sddi "), "trước đi ");
    assert_eq!(chat("vieej c"), "vieej c");
    assert_eq!(chat("nguoif w"), "người ");
    assert_eq!(chat("nguoif w<"), "nguoif w");
}

#[test]
fn in_a_composition_a_key_goes_back_once_the_next_word_ends() {
    assert_eq!(composed(true, false, "nguoif wddi "), "người đi ");
    assert_eq!(composed(true, false, "truowc sddi "), "trước đi ");
    assert_eq!(composed(true, false, "lamfv ieecj "), "làm việc ");
    assert_eq!(composed(true, false, "biet sao "), "biet sao ");
}

#[test]
fn in_a_composition_nothing_moves_at_once() {
    assert_eq!(composed(true, false, "truowc s"), "truowc s");
    assert_eq!(composed(true, false, "nguoif w"), "nguoif w");
}

#[test]
fn in_a_composition_backspace_puts_a_move_back() {
    assert_eq!(composed(true, false, "nguoif wddi <"), "nguoif wddi ");
    assert_eq!(composed(true, false, "lamfv ieecj <"), "làm ieecj ");
}

#[test]
fn in_a_composition_a_move_the_field_drops_leaves_the_keys() {
    assert_eq!(composed(true, true, "nguoif wddi "), composed(false, false, "nguoif wddi "));
    assert_eq!(composed(true, true, "truowc sddi "), composed(false, false, "truowc sddi "));
}

#[test]
fn in_a_composition_a_move_replaces_what_the_word_end_commits() {
    // The word end commits the word as it would without the move ("rooi"
    // comes back from "rôi"), not as the composition showed it. The core
    // keeps a word that only lacks its tone where it was typed, so nothing
    // moves here, the same in place.
    assert_eq!(composed(true, false, "hieeu rooi "), "hieeu rooi ");
    assert_eq!(typed("hieeu rooi "), "hieeu rooi ");
    for (keys, want) in [("hieeu rooif ", "hiểu rồi "), ("truowc sddi ", "trước đi "), ("ddi truowc sem ", "đi trước em ")] {
        assert_eq!(composed(true, false, keys), want, "{keys}");
        assert_eq!(typed(keys), want, "{keys}");
    }
}

#[test]
fn in_a_composition_a_click_keeps_the_word_but_stops_the_move() {
    assert_eq!(composed(true, false, "nguoif w|ddi "), composed(false, false, "nguoif wddi "));
    assert_eq!(composed(true, false, "truowc s|ddi "), composed(false, false, "truowc sddi "));
    // The next word moves again.
    assert!(composed(true, false, "an|ddi truowc sddi ").ends_with(" trước đi "));
}

fn composed_in_word(keys: &str) -> String {
    composed_reading(keys, true)
}

/// With `stayed`, the service tells each read that no click or caret key
/// came since the last key.
fn composed_reading(keys: &str, stayed: bool) -> String {
    let _turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    set_chat_shorthand(true, None);
    let s = store(&format!("w{}", keys.len()));
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(CAUTIOUS);
    w.set_wide_fixing(false);
    w.set_moves(true, false);
    let mut doc = String::new();
    STAYED.with(|c| c.set(stayed));
    type_composed_reading(&mut w, &mut doc, keys, false, true);
    doc
}

thread_local! {
    static STAYED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[test]
fn in_word_a_capital_autocorrect_gives_further_back_does_not_stop_the_move() {
    assert_eq!(composed_in_word("abc nguoif wddi "), "abc người đi ");
    // Word capitalizes "abc" while the next word is composed: seen only
    // once that word ends, it is text a move does not reach.
    assert_eq!(composed_in_word("abc !nguoif wddi "), "Abc người đi ");
    assert_eq!(composed_in_word("abc !truowc sddi "), "Abc trước đi ");
}

#[test]
fn text_changed_further_back_resets_unless_the_caret_stayed() {
    // The same words near the caret may be another place in the text
    // ("First: Subject: issue" and "Second: Subject: isue"): only the host's
    // watch can say the caret stayed.
    assert_eq!(composed_reading("abc !nguoif wddi ", false), "Abc nguoif wddi ");
    assert_eq!(composed_reading("abc nguoif wddi ", false), "abc người đi ");
}

#[test]
fn two_words_typed_together_are_not_read_as_a_tone_slip() {
    // The core takes a slip in a kept tail only when no key is lost.
    let off = GuessOptions { fixing: Fixing::Off, ..CAUTIOUS };
    for options in [CAUTIOUS, off] {
        assert_eq!(typed_with(options.clone(), true, 0, "bowvow "), "bơ vơ ", "{options:?}");
        assert_eq!(typed_with(options, true, 0, "cowmno "), "cơm no ");
    }
}

#[test]
fn a_neighbouring_tone_key_is_a_typo_fix() {
    // `a` read as the tone key `s` beside it only where typos are fixed.
    let off = GuessOptions { fixing: Fixing::Off, ..CAUTIOUS };
    assert_eq!(typed_with(CAUTIOUS, true, 0, "huowang "), "hướng ");
    // Nor are the keys split: "huơ" and "ang" do not go together.
    assert_eq!(typed_with(off, true, 0, "huowang "), "huơang ");
}

#[test]
fn a_capital_after_a_missed_space_is_not_read_as_a_tone_key() {
    // A capital starts a new word (a name): "cô An", not "cốn".
    assert_eq!(typed("cooAn "), "cô An ");
}

#[test]
fn fixing_typos_is_at_full_strength_by_default() {
    // One switch, as on Linux (ngosen/ngosen#1421): on, it fixes at its
    // strongest, words two or three keys off included.
    let on = GuessOptions::default();
    assert_eq!(typed_with(on, true, 0, "tooi chweir "), "tôi chửi ");
    assert_eq!(typed_with(on, true, 0, "ngay rhyws "), "ngay thứ ");
}

#[test]
fn wide_fixing_around_moves() {
    // What the default (strongest, with wide fixing) gives where the tests
    // above, without wide fixing, keep or repair the keys:
    // - a word begun by a key put back with Backspace stays as typed
    //   (ngosen/ngosen#1441);
    // - a word that only lacks its tone keeps its keys, so the tone key
    //   typed after the Space still moves back (ngosen/ngosen#1437);
    // - after Shift+Space, `s` stays in the composition: with "trước" on
    //   screen it almost always starts the next word.
    let on = GuessOptions::default();
    assert_eq!(typed_with(on, true, 0, "truowc s<ddi "), "truowc sddi ");
    assert_eq!(typed_with(on, true, 0, "hieeu rooi "), "hieeu rooi ");
    assert_eq!(typed_with(on, true, 0, "hieeu rooif "), "hiểu rồi ");
    assert_eq!(typed_with(on, true, 0, "hieeuk "), "hiệu ");
    assert_eq!(typed_with(on, true, 0, "nguoif^ddi truowc s"), "nguoif đi trước s");
}

#[test]
fn new_dictionary_lists_wait_for_backspace_to_put_a_move_back() {
    let _words = DICTIONARY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let _turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    set_chat_shorthand(false, None);
    let s = store("lists");
    let mut w = Word::new();
    w.set_guess(Some(&s));
    // As `typed` sets it up, whose "truowc s<" gives "truowc s".
    w.set_guess_options(CAUTIOUS);
    w.set_wide_fixing(false);
    w.set_moves(true, true);
    let mut doc = String::new();
    type_in_place(&mut w, &mut doc, "truowc s", 0);
    // The preload thread publishes the user's words between two keys.
    std::thread::spawn(|| wingosen_typing::set_dictionary_words(&["roé".to_string()])).join().unwrap();
    type_in_place(&mut w, &mut doc, "<", 0);
    wingosen_typing::set_dictionary_words(&[]);
    assert_eq!(doc, "truowc s");
}

/// Types `first`, then `then`, the way `typed` sets up; with `publish`,
/// another thread publishes dictionary words between the two.
fn typed_with_lists_published(first: &str, then: &str, publish: bool) -> String {
    let _turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    set_chat_shorthand(false, None);
    let s = store(&format!("lists-{publish}"));
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(CAUTIOUS);
    w.set_wide_fixing(false);
    w.set_moves(true, true);
    let mut doc = String::new();
    type_in_place(&mut w, &mut doc, first, 0);
    if publish {
        std::thread::spawn(|| wingosen_typing::set_dictionary_words(&["roé".to_string()])).join().unwrap();
    }
    type_in_place(&mut w, &mut doc, then, 0);
    wingosen_typing::set_dictionary_words(&[]);
    doc
}

#[test]
fn new_dictionary_lists_keep_the_sentence_a_tone_key_moves_back_into() {
    let _words = DICTIONARY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let plain = typed_with_lists_published("truowc ", "s ", false);
    assert!(plain.starts_with("trước"), "{plain:?}");
    assert_eq!(typed_with_lists_published("truowc ", "s ", true), plain);
}


/// Clicks at the end of `doc` and types `keys`; with `publish`, dictionary
/// words arrive just before the click.
fn typed_after_click(doc: &str, keys: &str, publish: bool) -> String {
    let _turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    set_chat_shorthand(false, None);
    let s = store(&format!("click-{publish}"));
    let mut w = Word::new();
    w.set_guess(Some(&s));
    w.set_guess_options(CAUTIOUS);
    w.set_wide_fixing(false);
    w.set_moves(true, true);
    let mut doc = doc.to_string();
    type_in_place(&mut w, &mut doc, "tooi ", 0);
    if publish {
        std::thread::spawn(|| wingosen_typing::set_dictionary_words(&["roé".to_string()])).join().unwrap();
    }
    w.reset();
    doc.push_str("ban");
    type_in_place(&mut w, &mut doc, keys, 0);
    wingosen_typing::set_dictionary_words(&[]);
    doc
}

#[test]
fn new_dictionary_lists_keep_the_word_clicked_into() {
    let _words = DICTIONARY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let plain = typed_after_click("", "s", false);
    assert_eq!(plain, "tôi bán");
    assert_eq!(typed_after_click("", "s", true), plain);
}

#[test]
fn technical_words_stay_as_typed() {
    for word in ["docx", "const", "passwd", "netstat", "sudo", "config", "cccd"] {
        assert_eq!(typed_with(GuessOptions::default(), true, 0, &format!("{word} ")), format!("{word} "));
        assert_eq!(typed_with(GuessOptions::default(), true, 0, &format!("mowr {word} ")), format!("mở {word} "));
    }
}

#[test]
fn a_mistyped_word_the_table_holds_is_fixed() {
    let _words = DICTIONARY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    assert_eq!(typed_with(GuessOptions::default(), true, 0, "owr frong nhaf "), "ở trong nhà ");
}

#[test]
fn a_typo_fix_adds_no_marks_no_key_typed() {
    // ngosen/ngosen#1509: with marks off, a fix may not add some.
    let _words = DICTIONARY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let on = GuessOptions::default();
    assert_eq!(typed_with(on, true, 0, "ddax frong "), "đã frong ");
    assert_eq!(typed_with(on, true, 0, "nhinf hco "), "nhìn cho ");
}

#[test]
fn my_words_are_never_fixed() {
    let _words = DICTIONARY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mine = ["tbong", "mihn", "hcung", "nhugn", "frong", "roé", "conf"];
    set_dictionary_words(&mine.map(String::from));
    let typed = |marks, keys| typed_with(GuessOptions { marks, ..GuessOptions::default() }, true, 0, keys);
    let cases = [
        ("tbong ", "tbong "),
        ("Tbong ", "Tbong "),
        ("owr tbong ", "ở tbong "),
        ("tbong, ", "tbong, "),
        ("mihn ", "mihn "),
        ("owr mihn ", "ở mihn "),
        ("hcung ", "hcung "),
        ("owr nhugn ", "ở nhugn "),
        ("frong ", "frong "),
        ("roes ", "roé "),
        // Keys that spell a Vietnamese word still type it.
        ("conf ", "còn "),
        // Other slips are still fixed.
        ("xem phmi ", "xem phim "),
    ];
    let got: Vec<_> = cases.iter().flat_map(|(keys, _)| [typed(false, *keys), typed(true, *keys)]).collect();
    set_dictionary_words(&[]);
    let want: Vec<_> = cases.iter().flat_map(|(_, w)| [w.to_string(), w.to_string()]).collect();
    assert_eq!(got, want);
    assert_eq!(typed(false, "tbong "), "thong ");
}

#[test]
fn my_accented_words_are_never_fixed() {
    let _words = DICTIONARY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let words = [
        ("đrăng", "ddrawng"),
        ("Đrăng", "DDrawng"),
        ("knông", "knoong"),
        ("phmí", "phmis"),
        ("tbông", "tboong"),
        ("nhgiã", "nhgiax"),
        ("trờii", "trowfii"),
        ("hôngg", "hoongg"),
        ("đắk", "ddawsk"),
        ("krông", "kroong"),
        ("roé", "roes"),
    ];
    let mut wrong = Vec::new();
    for (word, keys) in words {
        set_dictionary_words(&[word.to_string()]);
        for (before, shown) in [("", ""), ("owr ", "ở ")] {
            let got = typed_with(GuessOptions::default(), true, 0, &format!("{before}{keys} "));
            if got != format!("{shown}{word} ") {
                wrong.push(format!("{before}{keys}: {got}"));
            }
        }
    }
    set_dictionary_words(&[]);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn my_words_keep_the_letter_a_slipped_tone_key_shares() {
    let _words = DICTIONARY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let cases = [
        ("sao", "truowc sao ", "trước sao "),
        ("sau", "hieeu sau ", "hiếu sau "),
        ("sen", "truowc sen ", "trước sen "),
        ("sale", "truowc sale ", "trước sale "),
        ("figma", "hieeu figma ", "hiều figma "),
        ("jira", "hieeu jira ", "hiệu jira "),
        ("roé", "hieeu roes ", "hiểu roé "),
    ];
    let mut wrong = Vec::new();
    for chat in [false, true] {
        for (word, keys, want) in cases {
            set_dictionary_words(&[word.to_string()]);
            let got = typed_full(GuessOptions::default(), true, 0, chat, keys);
            if got != want {
                wrong.push(format!("chat {chat}, {keys}: {got}"));
            }
        }
        // A key alone types as without the list; with chat words on, "s" is one.
        let got = typed_full(GuessOptions::default(), true, 0, chat, "truowc s ");
        if got != if chat { "truowc s " } else { "trước  " } {
            wrong.push(format!("chat {chat}, s alone: {got}"));
        }
    }
    set_dictionary_words(&[]);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_word_added_to_the_dictionary_is_not_fixed() {
    let _words = DICTIONARY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    set_dictionary_words(&["cso".to_string()]);
    let kept = ["cso ", "Cso ", "owr cso "].map(|keys| typed_with(GuessOptions::default(), true, 0, keys));
    set_dictionary_words(&[]);
    assert_eq!(kept, ["cso ", "Cso ", "ở cso "]);
    assert_eq!(typed_with(GuessOptions::default(), true, 0, "cso "), "có ");
}
