//! `HeldKey` with a macro table, which the whole process shares: one test at
//! a time.

use std::sync::{Mutex, MutexGuard, PoisonError};

use wingosen_typing::{HeldKey, set_macros, set_raw_after_slash};

static TABLE: Mutex<()> = Mutex::new(());

fn table(rows: &[&str]) -> MutexGuard<'static, ()> {
    let one = TABLE.lock().unwrap_or_else(PoisonError::into_inner);
    set_macros(true, true, rows.iter().map(|r| r.to_string()).collect());
    one
}

#[test]
fn keys_are_kept_until_they_end() {
    let _one = table(&["h2o\tNước", "aa1\tâm một", "g.h\tGitHub"]);
    let mut held = HeldKey::from_keys("h");
    assert!(held.takes('2'));
    assert!(!held.takes('3'));
    held.push('2');
    held.push('o');
    assert_eq!(held.shown(), "h2o");
    for end in [Some(' '), Some(','), None] {
        assert_eq!(held.text(end).as_deref(), Some("Nước"));
    }
    assert_eq!(HeldKey::from_keys("aa1").shown(), "â1");
    assert_eq!(HeldKey::from_keys("aa1").text(Some(' ')).as_deref(), Some("âm một"));
    assert_eq!(HeldKey::from_keys("g.h").text(None).as_deref(), Some("GitHub"));
}

#[test]
fn other_text_stays_as_typed() {
    let _one = table(&["h2o\tNước", "1iqweb\thttps://iq.example/"]);
    let mut held = HeldKey::from_keys("1");
    assert!(!held.takes('0'));
    assert_eq!(held.ended(Some('0'), false), "10");
    // A Vietnamese word right behind the digit is still typed as one.
    let mut held = HeldKey::from_keys("1");
    for c in "tieengs".chars() {
        assert!(held.takes(c));
        held.push(c);
    }
    assert_eq!(held.shown(), "1tiếng");
    assert_eq!(held.text(Some(' ')), None);
    assert_eq!(held.ended(Some(' '), false), "1tiếng ");
}

#[test]
fn backspace_goes_back_to_the_keys() {
    let _one = table(&["h2o\tNước", "aa1\tâm một"]);
    let mut held = HeldKey::from_keys("h2p");
    held.back();
    held.push('o');
    assert_eq!(held.text(Some(' ')).as_deref(), Some("Nước"));
    let mut held = HeldKey::from_keys("aa1");
    held.back();
    assert_eq!((held.shown().as_str(), held.letters()), ("â", Some("aa")));
    held.back();
    assert_eq!((held.shown().as_str(), held.letters()), ("", None));
    // `h2aa` shows `h2â`: one Backspace leaves `h2`, and the key goes on.
    let mut held = HeldKey::from_keys("h2aa");
    held.back();
    assert_eq!(held.shown(), "h2");
    held.push('o');
    assert_eq!(held.text(Some(' ')).as_deref(), Some("Nước"));
}

#[test]
fn symbols_before_a_key_stay() {
    let _one = table(&["(c)\t©", ">=\t≥", "h2o\tNước"]);
    let mut held = HeldKey::from_keys("(");
    assert!(held.takes('>'));
    held.push('>');
    assert!(held.takes('='));
    held.push('=');
    assert_eq!(held.text(Some(' ')).as_deref(), Some("(≥"));
    assert_eq!(HeldKey::from_keys("(h2o").text(Some(')')).as_deref(), Some("(Nước"));
    assert_eq!(HeldKey::from_keys("(c)").text(Some(' ')).as_deref(), Some("©"));
}

#[test]
fn a_macro_of_letters_still_expands() {
    let _one = table(&["vn\tViệt Nam", "vn.co\thttps://vn.example/"]);
    let mut held = HeldKey::from_keys("vn");
    assert!(held.takes('.'));
    held.push('.');
    assert_eq!(held.shown(), "vn.");
    assert_eq!(held.ended(Some(' '), false), "Việt Nam. ");
    assert_eq!(held.left(false), "Việt Nam.");
    // Not behind other letters.
    assert_eq!(held.ended(Some(' '), true), "vn. ");
    assert_eq!(HeldKey::from_keys("vn.co").text(Some(' ')).as_deref(), Some("https://vn.example/"));
}

#[test]
fn a_path_is_not_kept() {
    let _one = table(&["(/temp)\tx", "a/b\ty"]);
    set_raw_after_slash(true);
    assert!(!HeldKey::from_keys("(").takes('/'));
    assert!(HeldKey::from_keys("a").takes('/'));
    set_raw_after_slash(false);
    assert!(HeldKey::from_keys("(").takes('/'));
}
