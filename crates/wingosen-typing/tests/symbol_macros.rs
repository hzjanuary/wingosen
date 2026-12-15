//! Macro keys with symbols, looked up as the service does when Space ends
//! one. Its own test binary: the macro table is shared by the process.

use wingosen_typing::{RunKey, SymbolRun, at_word_start, set_macros, symbol_candidates, symbol_keys_on, symbol_text};

fn table() {
    let lines = ["vn\tViệt Nam", ">=\t\u{2265}", "g.h\tGitHub", "(c)\t\u{a9}", "w.x\tX"].map(String::from).to_vec();
    set_macros(true, true, lines);
}

/// Types `keys` into `doc` the way the service follows them; Space looks the
/// run up and writes the text when the field shows the run at a word start.
fn typed(keys: &str) -> String {
    let mut run = SymbolRun::default();
    let mut doc = String::new();
    for ch in keys.chars() {
        let key = if ch == ' ' { RunKey::Space } else { RunKey::Typed(ch) };
        if let Some(r) = run.key(key, true)
            && at_word_start(&doc, &r)
            && let Some((k, text)) = symbol_candidates(&r).find_map(|k| symbol_text(k).map(|t| (k, t)))
        {
            doc.truncate(doc.len() - k.len());
            doc.push_str(&text);
        }
        doc.push(ch);
    }
    doc
}

#[test]
fn space_after_a_symbol_key_gives_its_text() {
    table();
    assert!(symbol_keys_on());
    assert_eq!(typed(">= "), "\u{2265} ");
    assert_eq!(typed("a >= b "), "a \u{2265} b ");
    assert_eq!(typed("(>= "), "(\u{2265} ");
    assert_eq!(typed("g.h "), "GitHub ");
    assert_eq!(typed("(c) "), "\u{a9} ");
    // Capitalized as typed, as the table says.
    assert_eq!(typed("G.H "), "GITHUB ");
    // Controls: not at a word start, no such key, letters only.
    assert_eq!(typed("x>= "), "x>= ");
    assert_eq!(typed(">=x "), ">=x ");
    assert_eq!(symbol_text("vn"), None);
    // In the same test: the table is shared by the tests' threads.
    set_macros(false, true, vec![">=\t\u{2265}".to_string()]);
    assert!(!symbol_keys_on());
    assert_eq!(symbol_text(">="), None);
}
