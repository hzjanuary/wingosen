//! The input method ends the word being typed only when the typing settings
//! change, not when a saved setting leaves them as they were (the taskbar
//! icon). Each word compares with the settings it was built with: in a
//! process with several input threads, the first to read the new settings
//! must not hide the change from the others. Its own process: the settings
//! are global.

use wingosen_typing::{TypingSettings, Word, set_settings};

#[test]
fn a_word_sees_a_change_from_the_settings_it_was_built_with() {
    let telex = TypingSettings::default();
    let vni = TypingSettings { input_method: "VNI".to_string(), ..telex.clone() };
    set_settings(telex.clone());
    let mut first = Word::new();
    let mut second = Word::new();
    assert_eq!(first.type_key('a', ""), "a");
    assert_eq!(second.type_key('a', ""), "a");
    assert!(!first.built_for_other(&telex));

    // The first thread takes up VNI; the second still sees the change.
    set_settings(vni.clone());
    assert!(first.built_for_other(&vni));
    first.reload();
    assert!(second.built_for_other(&vni));

    // A word not typed yet has nothing to end.
    assert!(!Word::new().built_for_other(&vni));
    // Once reloaded and typed again, it is built for VNI.
    assert_eq!(first.type_key('a', ""), "a");
    assert!(!first.built_for_other(&vni));
}
