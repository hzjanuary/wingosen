//! The settings window (C#) and the input method (Rust) share
//! `settings/keys.tsv`. These checks keep the Rust side in step with it:
//! every key is read, and the defaults match the core's.

use wingosen_typing::{INPUT_METHODS, TypingSettings};

struct Key {
    name: String,
    kind: String,
    default: String,
    values: Vec<String>,
}

fn keys() -> Vec<Key> {
    let text = include_str!("../../../settings/keys.tsv");
    text.lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            assert_eq!(f.len(), 4, "four tab-separated fields: {l:?}");
            Key {
                name: f[0].to_string(),
                kind: f[1].to_string(),
                default: f[2].to_string(),
                values: f[3].split('|').map(str::to_string).collect(),
            }
        })
        .collect()
}

fn key(name: &str) -> Key {
    keys().into_iter().find(|k| k.name == name).unwrap_or_else(|| panic!("{name} missing"))
}

const CONFIG: &str = include_str!("../../wingosen-tsf/src/config.rs");

#[test]
fn every_key_is_read_by_the_input_method() {
    for k in keys() {
        assert!(CONFIG.contains(&format!("w!(\"{}\")", k.name)), "config.rs does not read {}", k.name);
        assert!(matches!(k.kind.as_str(), "string" | "dword"), "{}: type {}", k.name, k.kind);
        assert!(k.values.contains(&k.default), "{}: default not among its values", k.name);
    }
}

#[test]
fn input_methods_are_the_cores_that_a_us_layout_can_type() {
    let k = key("InputMethod");
    // The French VNI preset needs é, è, ç, à, which the US layout the
    // profile keeps never types; config.rs refuses it.
    let typable: Vec<String> =
        INPUT_METHODS.iter().filter(|m| !m.starts_with("VNI B")).map(|m| m.to_string()).collect();
    assert_eq!(k.values, typable);
    assert_eq!(k.default, TypingSettings::default().input_method);
}

#[test]
fn modern_style_default_matches_the_core() {
    let k = key("ModernStyle");
    let on = TypingSettings::default().modern_tone_place;
    assert_eq!(k.default, if on { "1" } else { "0" });
}

#[test]
fn every_mode_is_one_config_rs_knows() {
    let k = key("Mode");
    for v in &k.values {
        // "auto" is the fallback arm; the others are matched by name.
        assert!(v == "auto" || CONFIG.contains(&format!("Some(\"{v}\")")), "config.rs does not know Mode {v}");
    }
    assert_eq!(k.default, "auto");
}
