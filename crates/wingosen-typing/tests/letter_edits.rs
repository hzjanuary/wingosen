//! The edits that turn the text before the caret into its rewrite letter by
//! letter, so in Word each letter kept keeps its style.

use wingosen_typing::{Edit, letter_edits};

fn applied(old: &str, edits: &[Edit]) -> String {
    let mut units: Vec<u16> = old.encode_utf16().collect();
    for e in edits.iter().rev() {
        units.splice(e.start..e.start + e.len, e.insert.encode_utf16());
    }
    String::from_utf16(&units).unwrap()
}

#[test]
fn only_the_letters_that_change_are_written() {
    let e = letter_edits("được ", "đượcd");
    assert_eq!(e.len(), 1);
    assert_eq!((e[0].start, e[0].len, e[0].insert.as_str()), (4, 1, "d"));
    // A move: the letters both words keep stay where they are, and each
    // letter replaced is its own edit, so it takes the style of the one it
    // replaces.
    let e: Vec<_> = letter_edits("nguoif wđi ", "người đi ").into_iter().map(|e| (e.start, e.len, e.insert)).collect();
    let want = [(2, 1, "ư"), (3, 1, "ờ"), (5, 1, ""), (7, 1, "")];
    assert_eq!(e, want.map(|(s, l, i)| (s, l, i.to_string())));
}

#[test]
fn the_edits_give_the_rewrite() {
    for (old, new) in [
        ("nguoif wđi ", "người đi "),
        ("truowc sđi ", "trước đi "),
        ("người đi ", "nguoif wđi "),
        ("được ", "đượcd"),
        ("ko ", "không "),
        ("abc", "abc"),
        ("", "x"),
        ("x", ""),
        ("😀a ", "😀b "),
    ] {
        let e = letter_edits(old, new);
        assert_eq!(applied(old, &e), new, "{old:?} -> {new:?}");
        assert!(e.windows(2).all(|w| w[0].start + w[0].len <= w[1].start), "in order: {old:?}");
    }
    assert!(letter_edits("abc", "abc").is_empty());
}
