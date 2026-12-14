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
    // A move: the letters both words keep stay where they are.
    let e = letter_edits("nguoif wđi ", "người đi ");
    let kept = "nguoif wđi ".chars().count() - e.iter().map(|e| e.len).sum::<usize>();
    assert_eq!(kept, 7, "n g i, the space, đ i and the last space stay");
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
        assert!(e.windows(2).all(|w| w[0].start + w[0].len < w[1].start), "apart and in order: {old:?}");
    }
    assert!(letter_edits("abc", "abc").is_empty());
}
