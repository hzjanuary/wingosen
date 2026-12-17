//! Words that start with `/`: the host's rule against the core's. The
//! option is global, so the tests that set it take turns.

use std::sync::{Mutex, PoisonError};

use ngosen_bamboo::typing::{Key, Typing};
use wingosen_typing::{SlashRun, TypingSettings, lists, run_in, set_raw_after_slash, starts_with_slash};

static TURN: Mutex<()> = Mutex::new(());

/// Every string of up to `len` keys from `keys`.
fn strings(keys: &[char], len: usize) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut last = vec![String::new()];
    for _ in 0..len {
        last = last.iter().flat_map(|s| keys.iter().map(move |&k| format!("{s}{k}"))).collect();
        all.extend(last.iter().cloned());
    }
    all
}

/// Typed forward from an empty field, the host's run says the next letter is
/// typed as it is exactly when the core leaves it to the app.
#[test]
fn the_run_agrees_with_the_core_on_keys_typed_forward() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    set_raw_after_slash(true);
    let settings = TypingSettings { raw_after_slash: true, ..TypingSettings::default() };
    let mut raw_seen = 0;
    for keys in strings(&['/', 'd', 'a', '.', '(', ',', '~', ' ', '\t'], 5) {
        let mut core = Typing::new(&settings, &lists());
        let mut run = SlashRun::default();
        run.read("", true);
        for c in keys.chars() {
            core.key(Key::Char(c));
            core.take_commit();
            run.key(c);
        }
        let core_raw = !core.peek(Key::Char('a')).took;
        assert_eq!(run.raw(), core_raw, "{keys:?}");
        raw_seen += usize::from(core_raw);
    }
    assert!(raw_seen > 100, "{raw_seen}");
}

#[test]
fn the_rule_reads_the_run_as_the_core_does() {
    for run in ["/", "/dd", "./dd", "../x", "~/x", "(/x", "`/cost", "\"/x", "/usr/share", "/dd,", "/cost)", "//x"] {
        assert!(starts_with_slash(run), "{run:?}");
    }
    for run in ["", "dd", "km/h", "x./dd", "https://x/dd", "@tên", "/đi", "(", ".", ",/dd", "a/"] {
        assert!(!starts_with_slash(run), "{run:?}");
    }
}

#[test]
fn the_run_starts_at_any_break_a_field_shows() {
    for text in ["a /dd", "a\t/dd", "a\n/dd", "a\r/dd", "a\u{a0}/dd", "a\u{200b}/dd", "a\u{feff}/dd", "a\u{b}/dd", "\u{fffc}/dd"] {
        assert_eq!(run_in(text, false), Some("/dd"), "{text:?}");
    }
    // No break: the start is known only when the text reaches the field's.
    assert_eq!(run_in("/dd", true), Some("/dd"));
    assert_eq!(run_in("/dd", false), None);
    assert_eq!(run_in("", true), Some(""));
}

#[test]
fn backspace_and_moves_keep_the_run_or_make_it_unknown() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    set_raw_after_slash(true);
    let mut run = SlashRun::default();
    assert!(run.unknown() && !run.raw());
    run.read("ab ", false);
    for c in "/d".chars() {
        run.key(c);
    }
    assert!(run.raw());
    run.back();
    run.back();
    // Back to the word start: a letter there types Vietnamese.
    assert!(!run.raw() && !run.unknown());
    run.back();
    // Past it: what came before is not known from the keys.
    assert!(run.unknown());
    run.read("x /ab", false);
    assert!(run.raw());
    run.moved();
    assert!(run.unknown() && !run.raw());
    // Off: never as typed.
    run.read("/ab", true);
    set_raw_after_slash(false);
    assert!(!run.raw());
    set_raw_after_slash(true);
}

#[test]
fn backspace_in_a_word_with_tones_makes_the_run_unknown() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    set_raw_after_slash(true);
    // Telex `dd` shows `đ`: one Backspace empties the field, not one key.
    let mut run = SlashRun::default();
    run.read("", true);
    run.key('d');
    run.key('d');
    run.back();
    assert!(run.unknown());
}

#[test]
fn a_long_path_stays_as_typed_and_a_read_without_a_break_keeps_it() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    set_raw_after_slash(true);
    let mut run = SlashRun::default();
    run.read("", true);
    for c in "/a".repeat(400).chars() {
        run.key(c);
    }
    assert!(run.raw());
    for _ in 0..300 {
        run.back();
    }
    assert!(run.raw());
    // A read of the field's last 512 units finds no break: the keys still tell.
    run.read(&"/a".repeat(256), false);
    assert!(run.raw());
    // A non-ASCII key past the kept part: what the run is cannot be told.
    for c in "/a".repeat(300).chars() {
        run.key(c);
    }
    run.key('é');
    assert!(run.unknown());
}
