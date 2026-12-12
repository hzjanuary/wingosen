//! w and brackets through the word the service types, with each mode. Its
//! own process: the typing settings are global.

use wingosen_typing::{BracketMode, TypingSettings, W2uMode, Word, set_settings, trailing_word};

/// Types `keys` as the in-place route does: a word end previewed first,
/// a letter asked about first, the field synced after each key.
fn typed(keys: &str) -> String {
    let mut w = Word::new();
    let mut doc = String::new();
    for ch in keys.chars() {
        let before = trailing_word(&doc).unwrap_or("").to_string();
        let end = w.is_word_end(ch);
        w.set_gives_back(end);
        let rewrite = if end {
            w.end_changes(ch)
        } else {
            w.would_change(ch)
        };
        if rewrite {
            let new = w.type_key(ch, &before).to_string();
            doc.truncate(doc.len() - before.len());
            doc.push_str(&new);
        } else {
            doc.push(ch);
        }
        w.sync(trailing_word(&doc).unwrap_or(""));
    }
    doc
}

fn with(settings: TypingSettings, cases: &[(&str, &str)]) {
    set_settings(settings.clone());
    for (keys, want) in cases {
        assert_eq!(typed(keys), *want, "{keys:?} with {settings:?}");
    }
}

// One test: the settings are global to the process.
#[test]
fn w_and_brackets_follow_their_modes() {
    let telex = TypingSettings::default();
    // Not at the start (the default): "uw" and "nhw" give ư, "w" alone stays.
    with(
        telex.clone(),
        &[
            ("w ", "w "),
            ("tuw ", "tư "),
            ("nhw ", "như "),
            ("t[ ", "t[ "),
        ],
    );
    with(
        TypingSettings {
            w2u: W2uMode::Everywhere,
            ..telex.clone()
        },
        &[("w ", "ư "), ("tuw ", "tư ")],
    );
    with(
        TypingSettings {
            w2u: W2uMode::Disabled,
            ..telex.clone()
        },
        &[("w ", "w "), ("tuw ", "tư "), ("nhw ", "nhw ")],
    );
    with(
        TypingSettings {
            brackets: BracketMode::NonStart,
            ..telex.clone()
        },
        &[("t[ ", "tơ "), ("ch]a ", "chưa "), ("[ ", "[ ")],
    );
    with(
        TypingSettings {
            brackets: BracketMode::Everywhere,
            ..telex.clone()
        },
        &[("[ ", "ơ "), ("] ", "ư "), ("m[f ", "mờ "), ("{ ", "Ơ ")],
    );
    // VNI takes both too.
    let vni = TypingSettings {
        input_method: "VNI".into(),
        ..telex
    };
    with(vni.clone(), &[("w ", "w "), ("nhw ", "như "), ("[ ", "[ ")]);
    with(
        TypingSettings {
            w2u: W2uMode::Everywhere,
            brackets: BracketMode::Everywhere,
            ..vni
        },
        &[("w ", "ư "), ("[ ", "ơ "), ("t[ ", "tơ ")],
    );
}
