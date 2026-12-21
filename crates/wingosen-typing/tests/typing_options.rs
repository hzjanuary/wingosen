//! w and brackets through the word the service types, with each mode. Its
//! own process: the typing settings are global, so the tests take turns.

use std::sync::{Mutex, PoisonError};

use wingosen_typing::{
    BracketMode, TypingSettings, W2uMode, Word, composes_inside_words_only, set_settings, trailing_word,
};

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

static TURN: Mutex<()> = Mutex::new(());

#[test]
fn w_and_brackets_follow_their_modes() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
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
    // Typed twice, a bracket is a bracket again and ends the word (ngosen/ngosen#1521).
    with(
        TypingSettings {
            brackets: BracketMode::Everywhere,
            ..telex.clone()
        },
        &[("[[ ", "[ "), ("t[[ ", "t[ "), ("[[toois ", "[tối ")],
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

/// Routes that read the word a key late read it first only for the keys
/// `composes_inside_words_only` names: every other key must compose or not
/// whatever word comes before it.
#[test]
fn only_the_named_keys_compose_by_the_word_before_them() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut named = 0;
    for method in ["Telex", "VNI", "Telex + VNI + VIQR", "Microsoft layout"] {
        for brackets in [BracketMode::Disabled, BracketMode::NonStart, BracketMode::Everywhere] {
            set_settings(TypingSettings { input_method: method.into(), brackets, ..TypingSettings::default() });
            for c in (' '..='~').filter(|c| !c.is_alphabetic()) {
                let alone = Word::new().composes_with(c);
                let mut after = Word::new();
                after.sync("t");
                if alone != after.composes_with(c) {
                    assert!(composes_inside_words_only(c), "{c:?} with {method}, {brackets:?}");
                    named += 1;
                }
            }
        }
    }
    // The four brackets, with each input method that takes them.
    assert!(named > 0);
}
