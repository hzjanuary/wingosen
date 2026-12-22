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
const TRAY: &str = include_str!("../../ngosen-tray/src/app.rs");
/// Settings only the tray program reads.
const TRAY_ONLY: &[&str] = &["UpdateCheck"];

#[test]
fn every_key_is_read_by_the_input_method() {
    for k in keys() {
        let reader = if TRAY_ONLY.contains(&k.name.as_str()) { TRAY } else { CONFIG };
        assert!(reader.contains(&format!("w!(\"{}\")", k.name)), "{} is not read", k.name);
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
    // The tray menu lists the same ones.
    let offered: Vec<String> = wingosen_typing::offered_input_methods().map(str::to_string).collect();
    assert_eq!(offered, k.values);
    assert_eq!(k.default, TypingSettings::default().input_method);
}

#[test]
fn modern_style_default_matches_the_core() {
    let k = key("ModernStyle");
    let on = TypingSettings::default().modern_tone_place;
    assert_eq!(k.default, if on { "1" } else { "0" });
}

#[test]
fn restore_default_matches_the_core() {
    let k = key("AutoNonVnRestore");
    assert_eq!(k.values, ["1", "0"]);
    let on = TypingSettings::default().restore_non_vietnamese;
    assert_eq!(k.default, if on { "1" } else { "0" });
}


#[test]
fn short_typing_is_off_until_1_as_in_the_core() {
    let core = TypingSettings::default();
    for (name, field, on) in [("ShortFinals", "short_finals", core.short_finals), ("ShortOnsets", "short_onsets", core.short_onsets)] {
        let k = key(name);
        assert_eq!(k.values, ["1", "0"]);
        assert_eq!(k.default, if on { "1" } else { "0" });
        assert!(CONFIG.contains(&format!("settings.{field} = dword_value(&w!(\"{name}\")) == Some(1);")), "{name}");
    }
}

#[test]
fn w_and_bracket_values_are_the_linux_names_with_the_cores_defaults() {
    use wingosen_typing::{BracketMode, W2uMode, bracket_mode, w2u_mode};
    let w = key("W2U");
    let b = key("BracketTransform");
    assert_eq!(w.values, ["disabled", "non-start", "everywhere"]);
    assert_eq!(b.values, w.values);
    let modes: Vec<_> = w.values.iter().map(|v| w2u_mode(v)).collect();
    assert_eq!(modes, [Some(W2uMode::Disabled), Some(W2uMode::NonStart), Some(W2uMode::Everywhere)]);
    let modes: Vec<_> = b.values.iter().map(|v| bracket_mode(v)).collect();
    assert_eq!(modes, [Some(BracketMode::Disabled), Some(BracketMode::NonStart), Some(BracketMode::Everywhere)]);
    assert_eq!(w2u_mode(&w.default), Some(TypingSettings::default().w2u));
    assert_eq!(bracket_mode(&b.default), Some(TypingSettings::default().brackets));
    // As the Linux file spells them, and unknown values.
    assert_eq!(w2u_mode("Non-Start"), Some(W2uMode::NonStart));
    assert_eq!(w2u_mode("2"), None);
    assert_eq!(bracket_mode(""), None);
}

#[test]
fn raw_word_after_slash_is_on_unless_0_as_on_linux() {
    let k = key("RawWordAfterSlash");
    assert_eq!((k.kind.as_str(), k.default.as_str()), ("dword", "1"));
    assert_eq!(k.values, ["1", "0"]);
    // Nothing read yet: on.
    assert!(wingosen_typing::raw_after_slash_on());
}

#[test]
fn lock_word_key_values_mean_what_the_window_says() {
    use wingosen_typing::{TapKey, lock_word_key};
    let k = key("LockWordKey");
    assert_eq!(k.values, ["ctrl", "shift", "off"]);
    assert_eq!(lock_word_key(Some("ctrl")), Some(Some(TapKey::Ctrl)));
    assert_eq!(lock_word_key(Some("shift")), Some(Some(TapKey::Shift)));
    assert_eq!(lock_word_key(Some("off")), Some(None));
    // Unset reads as the table's default.
    assert_eq!(lock_word_key(None), lock_word_key(Some(&k.default)));
    // The window matches values without case; so does the input method.
    assert_eq!(lock_word_key(Some("Shift")), Some(Some(TapKey::Shift)));
    assert_eq!(lock_word_key(Some("alt")), None);
}

#[test]
fn tray_icon_values_mean_what_the_window_says() {
    use wingosen_typing::{tray_hidden, tray_letters};
    let k = key("TrayIcon");
    assert_eq!(k.values, ["colour", "letters", "hidden"]);
    assert!(!tray_letters(Some("colour")));
    assert!(tray_letters(Some("letters")));
    assert!(tray_letters(Some("Letters")));
    assert_eq!(tray_letters(None), tray_letters(Some(&k.default)));
    assert!(!tray_letters(Some("hidden")));
    assert!(tray_hidden(Some("hidden")));
    assert!(tray_hidden(Some("Hidden")));
    assert!(!tray_hidden(Some("colour")));
    assert!(!tray_hidden(Some("letters")));
    assert_eq!(tray_hidden(None), tray_hidden(Some(&k.default)));
}

#[test]
fn the_macro_page_checks_the_input_methods_limits() {
    let code = include_str!("../../../settings/MacroFile.cs");
    let xaml = include_str!("../../../settings/MacrosPart.xaml");
    let constant = |name: &str| -> usize {
        let at = code.find(&format!("public const int {name} = ")).unwrap_or_else(|| panic!("{name} missing"));
        let rest = &code[at..];
        rest[rest.find('=').unwrap() + 1..rest.find(';').unwrap()].trim().parse().unwrap()
    };
    assert_eq!(constant("MaxKey"), wingosen_typing::MAX_WORD_CHARS);
    assert_eq!(constant("MaxText"), wingosen_typing::MAX_TEXT_CHARS);
    assert_eq!(constant("MaxEntries"), wingosen_typing::MAX_ENTRIES);
    let store = include_str!("../../../settings/WordRules.cs");
    let mark = "public const int MaxDictionaryWords = ";
    let at = store.find(mark).expect("MaxDictionaryWords missing") + mark.len();
    assert_eq!(store[at..at + store[at..].find(';').unwrap()].parse::<usize>().unwrap(), wingosen_typing::MAX_DICTIONARY_WORDS);
    let mark = "public const int MaxDictionaryWordChars = ";
    let at = store.find(mark).expect("MaxDictionaryWordChars missing") + mark.len();
    assert_eq!(store[at..at + store[at..].find(';').unwrap()].parse::<usize>().unwrap(), wingosen_typing::MAX_DICTIONARY_WORD_CHARS);
    let mark = "public const string VietnameseLetters = \"";
    let letters = code.find(mark).expect("VietnameseLetters missing") + mark.len();
    let letters = &code[letters..];
    assert_eq!(&letters[..letters.find('"').unwrap()], wingosen_typing::VIETNAMESE_LETTERS);
    // C# and Rust escape the same way: the literals match as written.
    let mark = "public const string KeySymbols = \"";
    let symbols = &code[code.find(mark).expect("KeySymbols missing") + mark.len()..];
    let written = &symbols[..symbols.find("\";").unwrap()];
    assert_eq!(written.replace("\\\\", "\\").replace("\\\"", "\""), wingosen_typing::KEY_SYMBOLS);
    // The key field stops at the same length; the text field is checked
    // in characters by the page, as the input method counts them.
    assert!(xaml.contains(&format!("MaxLength=\"{}\"", wingosen_typing::MAX_WORD_CHARS)));
    assert!(!xaml.contains(&format!("MaxLength=\"{}\"", wingosen_typing::MAX_TEXT_CHARS)));
}

#[test]
fn macro_switches_mean_what_the_window_says() {
    use wingosen_typing::{capitalize_macros, chat_shorthand_on, macros_on};
    let switches: [(&str, fn(Option<u32>) -> bool); 3] =
        [("Macros", macros_on), ("CapitalizeMacros", capitalize_macros), ("ChatShorthand", chat_shorthand_on)];
    for (name, read) in switches {
        let k = key(name);
        assert_eq!(k.values, ["1", "0"], "{name}");
        assert!(read(Some(1)), "{name}");
        assert!(!read(Some(0)), "{name}");
        // Unset reads as the table's default.
        assert_eq!(read(None), read(Some(k.default.parse().unwrap())), "{name}");
    }
}

#[test]
fn guess_settings_mean_what_the_window_says() {
    use wingosen_typing::{Fixing, GuessOptions, guess_options};
    let marks = key("GuessDiacritics");
    let fix = key("FixTypos");
    assert_eq!(marks.values, ["1", "0"]);
    assert_eq!(fix.values, ["1", "0"]);
    let table = guess_options(Some(marks.default.parse().unwrap()), Some(fix.default.parse().unwrap()));
    // Unset reads as the table's defaults, which are Linux's for new
    // installs: marks off, fixing off.
    assert_eq!(guess_options(None, None), table);
    assert_eq!(table, GuessOptions { marks: false, fixing: Fixing::Off });
    // On means the strongest level (one switch, no level).
    assert_eq!(guess_options(Some(0), Some(1)), GuessOptions::default());
    assert_eq!(GuessOptions::default().fixing, Fixing::Strong);
    assert_eq!(guess_options(Some(1), Some(0)), GuessOptions { marks: true, fixing: Fixing::Off });
    // Values the window does not offer read as its defaults.
    assert_eq!(guess_options(Some(2), Some(2)), table);
    // The level is no setting any more.
    assert!(keys().iter().all(|k| k.name != "GuessFixStrength"));
}

#[test]
fn learning_settings_mean_what_the_window_says() {
    use wingosen_typing::{keep_after, learn_on};
    let learn = key("LearnDiacritics");
    let keep = key("KeepAfter");
    assert_eq!(learn.values, ["1", "0"]);
    assert_eq!(keep.values, ["1", "2", "3"]);
    // Unset reads as the table's defaults, which are Linux's: learning on,
    // a word stays as typed after it is put back twice.
    assert_eq!(learn_on(None), learn_on(Some(learn.default.parse().unwrap())));
    assert!(learn_on(None));
    assert_eq!(keep_after(None), keep.default.parse::<u8>().unwrap());
    for v in &keep.values {
        assert_eq!(keep_after(Some(v.parse().unwrap())), v.parse::<u8>().unwrap());
    }
    assert!(!learn_on(Some(0)));
}

#[test]
fn the_guess_settings_read_and_write_what_the_input_method_does() {
    let code = include_str!("../../../settings/AdvancedPage.xaml.cs");
    let xaml = include_str!("../../../settings/AdvancedPage.xaml");
    let typing = include_str!("../../../settings/TypingPage.xaml.cs");
    // Only 1 turns marks or fixing on, as `guess_options`.
    assert!(code.contains(r#"Store.Get("GuessDiacritics") == "1""#));
    assert!(typing.contains(r#"Store.Get("FixTypos") == "1""#));
    // Fixing is one switch: the page offers no level.
    assert!(!code.contains("GuessFixStrength") && !xaml.contains("Strength"));
    // Only 0 turns learning off, as `learn_on`.
    assert!(typing.contains(r#"Store.Get("LearnDiacritics") != "0""#));
    for value in key("KeepAfter").values {
        assert!(xaml.contains(&format!("Tag=\"{value}\"")), "the count list offers {value}");
    }
    // The window forgets through the DLL's export, not by writing the files.
    let lib = include_str!("../../wingosen-tsf/src/lib.rs");
    let learned = include_str!("../../../settings/Learned.cs");
    assert!(lib.contains("extern \"system\" fn NgoSenForgetLearned() -> i32"));
    assert!(learned.contains("\"NgoSenForgetLearned\""));
    assert!(lib.contains("extern \"system\" fn NgoSenLearnedWords(out: *mut u16, cap: i32) -> i32"));
    assert!(learned.contains("\"NgoSenLearnedWords\""));
    assert!(lib.contains("extern \"system\" fn NgoSenForgetWord(text: *const u16, len: i32) -> i32"));
    assert!(learned.contains("\"NgoSenForgetWord\""));
    assert!(lib.contains("extern \"system\" fn NgoSenLearnedText(out: *mut u16, cap: i32) -> i32"));
    assert!(learned.contains("\"NgoSenLearnedText\""));
    assert!(lib.contains("extern \"system\" fn NgoSenTakeInLearned(text: *const u16, len: i32) -> i32"));
    assert!(learned.contains("\"NgoSenTakeInLearned\""));
    // Without it .NET passes the characters as ANSI.
    for name in ["WordsFn", "TextFn"] {
        let declared = learned.split(&format!("delegate int {name}(")).next().unwrap();
        assert!(declared.trim_end().ends_with("CharSet = CharSet.Unicode)]"), "{name}");
    }
}

#[test]
fn the_check_page_reads_the_focus_line_the_input_method_writes() {
    // settings/Machine.cs takes each app's last "focus: document yes|no, ..."
    // line from the log for the copied report.
    let service = include_str!("../../wingosen-tsf/src/service.rs");
    let page = include_str!("../../../settings/Machine.cs");
    assert!(service.contains("\"focus: document {}, context {}, "), "the focus line changed");
    assert!(page.contains("focus: document (?<doc>yes|no), "), "Machine.cs no longer matches the focus line");
    assert!(service.contains("fn yes_no(b: bool) -> &'static str"), "yes_no writes yes|no");
}

#[test]
fn convert_keys_are_the_cores_charsets_and_defaults() {
    let from = key("ConvertFrom");
    let to = key("ConvertTo");
    assert_eq!(from.values, wingosen_typing::charsets());
    assert_eq!(to.values, from.values);
    let d = wingosen_typing::ConvertSettings::default();
    assert_eq!((from.default.as_str(), to.default.as_str()), (d.from.as_str(), d.to.as_str()));
    assert_eq!(key("ConvertCase").default, d.case.to_string());
    assert_eq!(key("ConvertStripDiacritics").default, if d.strip_diacritics { "1" } else { "0" });
}

#[test]
fn convert_hotkey_values_are_the_keys_the_input_method_knows() {
    use wingosen_typing::{ConvertKey, convert_key};
    let k = key("ConvertHotkey");
    let keys: Vec<_> = k.values.iter().map(|v| convert_key(Some(v))).collect();
    assert_eq!(keys, [None, Some(ConvertKey::CtrlShiftF9), Some(ConvertKey::CtrlAltF9)]);
    assert_eq!(convert_key(Some(&k.default)), None);
}

#[test]
fn capital_switch_reads_as_one() {
    use wingosen_typing::{CapitalOptions, capital_options};
    let both = CapitalOptions { after_punctuation: true, start_of_text: true };
    // One switch, as on Linux (ngosen/ngosen#1426): AutoCapitalizeAfterPunctuation
    // turns on capitals after a sentence and at the start of a line.
    assert_eq!(capital_options(None, None), CapitalOptions::default());
    assert_eq!(capital_options(Some(1), None), both);
    assert_eq!(capital_options(Some(0), Some(0)), CapitalOptions::default());
    // Someone who had only the start-of-line switch on keeps capitals.
    assert_eq!(capital_options(None, Some(1)), both);
    assert_eq!(capital_options(Some(0), Some(1)), both);
    // The window keeps the one switch only.
    assert!(keys().iter().all(|k| k.name != "CapitalizeStartOfText"));
}

#[test]
fn output_charsets_are_ones_the_core_knows() {
    let k = key("OutputCharset");
    let offered: Vec<String> = wingosen_typing::OUTPUT_CHARSETS.iter().map(|c| c.to_string()).collect();
    assert_eq!(k.values, offered);
    assert_eq!(k.default, TypingSettings::default().output_charset);
    let known = wingosen_typing::charsets();
    for c in wingosen_typing::OUTPUT_CHARSETS {
        assert!(known.iter().any(|k| k == c), "{c} is not a core charset name");
    }
}

#[test]
fn a_backup_covers_every_value_the_window_saves() {
    let store = include_str!("../../../settings/Settings.cs");
    let backup = include_str!("../../../settings/Backup.cs");
    // Settings of keys.tsv are all taken but the ones named as left out.
    assert!(backup.contains("static readonly string[] leftOut = { \"Log\" };"));
    key("Log");
    // Values outside keys.tsv are constants of the store. A new one goes into
    // the backup, or here with the reason it stays out.
    let not_values = ["CapitalsCommand"];
    let mut seen = 0;
    for line in store.lines().filter(|l| l.contains("const string ")) {
        let (name, value) = line.split_once("const string ").unwrap().1.split_once(" = ").unwrap();
        let Some(value) = value.strip_prefix('"').and_then(|v| v.split('"').next()) else { continue };
        if not_values.contains(&name) {
            continue;
        }
        seen += 1;
        assert!(backup.contains(&format!("= \"{value}\";")), "{name}: the backup lacks {value}");
    }
    assert_eq!(seen, 4, "the macro table, the added words and the two capital switches");
    // The window writes settings nowhere else.
    for (file, code) in PAGES.iter().copied().chain([
        ("ChatShorthand.cs", include_str!("../../../settings/ChatShorthand.cs")),
        ("Machine.cs", include_str!("../../../settings/Machine.cs")),
    ]) {
        assert!(!code.contains(".SetValue("), "{file} writes the registry itself");
    }
}

/// The code of every page, and part of one, that saves settings.
const PAGES: &[(&str, &str)] = &[
    ("TypingPage.xaml.cs", include_str!("../../../settings/TypingPage.xaml.cs")),
    ("LearnedPage.xaml.cs", include_str!("../../../settings/LearnedPage.xaml.cs")),
    ("QuickPage.xaml.cs", include_str!("../../../settings/QuickPage.xaml.cs")),
    ("MacrosPart.xaml.cs", include_str!("../../../settings/MacrosPart.xaml.cs")),
    ("AdvancedPage.xaml.cs", include_str!("../../../settings/AdvancedPage.xaml.cs")),
    ("DictionaryPage.xaml.cs", include_str!("../../../settings/DictionaryPage.xaml.cs")),
    ("ConvertPage.xaml.cs", include_str!("../../../settings/ConvertPage.xaml.cs")),
    ("CheckPage.xaml.cs", include_str!("../../../settings/CheckPage.xaml.cs")),
    ("AboutPage.xaml.cs", include_str!("../../../settings/AboutPage.xaml.cs")),
];

#[test]
fn every_setting_is_on_one_page_or_left_out_on_purpose() {
    // Left out of the window as on Linux: whoever changed one keeps it.
    let hidden = ["RawWordAfterSlash", "CapitalizeMacros"];
    for k in keys() {
        // The capital switch goes by the store's constant.
        let name = if k.name == "AutoCapitalizeAfterPunctuation" { "Store.Capitals".into() } else { format!("\"{}\"", k.name) };
        let on: Vec<&str> = PAGES
            .iter()
            .filter(|(_, code)| ["Save(", "Save(this, ", "Changed("].iter().any(|call| code.contains(&format!("{call}{name}, "))))
            .map(|(file, _)| *file)
            .collect();
        let expected = if hidden.contains(&k.name.as_str()) { 0 } else { 1 };
        assert_eq!(on.len(), expected, "{} is saved on {on:?}", k.name);
    }
}
