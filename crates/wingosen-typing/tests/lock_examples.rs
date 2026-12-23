//! The settings window shows, for the chosen input method, two keys that the
//! lock key keeps apart. Each example must hold in the core: without the tap
//! the keys combine, with it they stay as typed. Its own process: the
//! settings are global.

use wingosen_typing::{INPUT_METHODS, TypingSettings, Word, set_settings};

/// The settings window's table: `("Telex", "d", "d", "dd"),` lines.
fn examples() -> Vec<(String, String, String, String)> {
    let words = include_str!("../../ngosen-settings/src/words.rs");
    let table = words.split_once("LOCK_EXAMPLES").unwrap().1;
    let table = table.split_once("= [").unwrap().1.split_once("];").unwrap().0;
    table
        .lines()
        .filter_map(|l| {
            let f: Vec<String> =
                l.trim().strip_prefix('(')?.strip_suffix("),")?.split(", ").map(|s| s.trim_matches('"').to_string()).collect();
            <[String; 4]>::try_from(f).ok().map(|[a, b, c, d]| (a, b, c, d))
        })
        .collect()
}

fn typed(first: &str, lock: bool, then: &str) -> String {
    let mut w = Word::new();
    let mut doc = String::new();
    for ch in first.chars() {
        doc = w.type_key(ch, &doc).to_string();
    }
    if lock {
        w.lock();
    }
    for ch in then.chars() {
        let before = doc.clone();
        doc = w.type_key(ch, &before).to_string();
    }
    doc
}

#[test]
fn each_input_method_has_an_example_the_lock_key_changes() {
    let examples = examples();
    let methods: Vec<&str> = examples.iter().map(|e| e.0.as_str()).collect();
    let typable: Vec<&str> = INPUT_METHODS.iter().copied().filter(|m| !m.starts_with("VNI B")).collect();
    assert_eq!(methods, typable, "one example per input method a setting may name");
    for (method, first, then, locked) in examples {
        set_settings(TypingSettings { input_method: method.clone(), ..TypingSettings::default() });
        assert_eq!(typed(&first, true, &then), locked, "{method}: with the tap");
        assert_ne!(typed(&first, false, &then), locked, "{method}: the keys combine without it");
    }
}
