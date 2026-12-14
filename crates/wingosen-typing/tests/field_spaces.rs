//! Chromium's contenteditable reports a trailing space as U+00A0: text read
//! from it still ends with the text we typed.

use wingosen_typing::{as_typed, ends_as_typed};

#[test]
fn a_trailing_no_break_space_reads_as_the_space_typed() {
    assert!(ends_as_typed("xin người đi\u{a0}", "người đi "));
    assert!(ends_as_typed("người\u{a0}đi\u{a0}", "người đi "));
    assert!(ends_as_typed("người đi ", "người đi "));
    assert_eq!(as_typed("người đi\u{a0}"), "người đi ");
}

#[test]
fn other_text_does_not_match() {
    // A Space typed does not match other text, nor a no-break space typed
    // a plain one.
    assert!(!ends_as_typed("người đi", "người đi "));
    assert!(!ends_as_typed("người đi ", "người đi\u{a0}"));
    assert!(!ends_as_typed("đi ", "người đi "));
    assert!(ends_as_typed("anything", ""));
}
