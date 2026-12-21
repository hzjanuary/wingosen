//! Input methods whose tone keys are digits retone a word with the caret
//! inside it, as Telex does with letters. Only digits the method reads as a
//! tone mark count; VIQR's punctuation marks stay as typed. Its own process:
//! the settings are global.

use wingosen_typing::{TypingSettings, retone_in_word, set_settings};

fn with(method: &str) {
    set_settings(TypingSettings { input_method: method.to_string(), ..TypingSettings::default() });
}

#[test]
fn digit_tone_keys_retone_per_input_method() {
    for method in ["VNI", "Telex + VNI", "Telex + VNI + VIQR"] {
        with(method);
        assert_eq!(retone_in_word("nhanh", '1').as_deref(), Some("nhánh"), "{method}");
        assert_eq!(retone_in_word("nhánh", '2').as_deref(), Some("nhành"), "{method}");
        assert_eq!(retone_in_word("nhánh", '0').as_deref(), Some("nhanh"), "{method}");
        // Keys that change a letter stay digits.
        for key in ['6', '7', '8', '9'] {
            assert_eq!(retone_in_word("nhanh", key), None, "{method} {key}");
        }
    }

    with("Microsoft layout");
    assert_eq!(retone_in_word("nhanh", '8').as_deref(), Some("nhánh"));
    assert_eq!(retone_in_word("nhanh", '5').as_deref(), Some("nhành"));
    for key in ['1', '2', '3', '4', '0'] {
        assert_eq!(retone_in_word("nhanh", key), None, "Microsoft layout {key}");
    }

    with("VIQR");
    for key in ['\'', '`', '?', '~', '.'] {
        assert_eq!(retone_in_word("nhanh", key), None, "VIQR {key:?}");
    }

    with("Telex");
    assert_eq!(retone_in_word("nhanh", '1'), None);
    assert_eq!(retone_in_word("nhanh", 's').as_deref(), Some("nhánh"));
}
