//! Which of Windows' own keys switches between English and Ngó Sen, in each of the two places the
//! keyboard can be listed. Windows keeps two keys, one between languages and one between the keyboards
//! of a language (`Keyboard Layout\Toggle`): "1" is Alt+Shift, "2" Ctrl+Shift, "3" none.

/// Where the keyboard is listed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    /// Under Vietnamese: the taskbar shows VIE and ENG, and the key between languages switches.
    Windows,
    /// Under an English language, as UniKey users expect: the taskbar keeps showing ENG, and the key
    /// between the keyboards of a language switches.
    English,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    CtrlShift,
    AltShift,
    /// Win+Space only.
    None,
}

impl Key {
    fn value(self) -> &'static str {
        match self {
            Key::AltShift => "1",
            Key::CtrlShift => "2",
            Key::None => "3",
        }
    }

    /// Any other value, such as the grave accent Windows offers for some languages, is no key here.
    fn from(value: &str) -> Key {
        match value {
            "1" => Key::AltShift,
            "2" => Key::CtrlShift,
            _ => Key::None,
        }
    }
}

/// The key that switches now, from the two values in effect.
pub fn key(style: Style, language: &str, layout: &str) -> Key {
    match style {
        Style::Windows => Key::from(language),
        Style::English => Key::from(layout),
    }
}

/// The two values to write, language then layout, for `key` to switch. The other of the two keeps the
/// user's value unless it is the same key: then, between languages it moves to the other of the two
/// keys, as someone with a third language still needs one, and between keyboards it goes off.
pub fn values(style: Style, key: Key, language: &str, layout: &str) -> (&'static str, &'static str) {
    let kept = |v: &str| Key::from(v).value();
    let clash = |v: &str| key != Key::None && Key::from(v) == key;
    match style {
        Style::Windows => (key.value(), if clash(layout) { "3" } else { kept(layout) }),
        Style::English => {
            let other = if key == Key::CtrlShift { Key::AltShift } else { Key::CtrlShift };
            (if clash(language) { other.value() } else { kept(language) }, key.value())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_read_from_the_switch_of_its_style() {
        assert_eq!(key(Style::Windows, "2", "3"), Key::CtrlShift);
        assert_eq!(key(Style::Windows, "1", "2"), Key::AltShift);
        assert_eq!(key(Style::English, "1", "2"), Key::CtrlShift);
        assert_eq!(key(Style::English, "2", "3"), Key::None);
        assert_eq!(key(Style::Windows, "4", "2"), Key::None);
    }

    #[test]
    fn the_windows_style_takes_the_key_from_the_layout_switch() {
        // Windows' defaults: Alt+Shift between languages, Ctrl+Shift between keyboards.
        assert_eq!(values(Style::Windows, Key::CtrlShift, "1", "2"), ("2", "3"));
        assert_eq!(values(Style::Windows, Key::AltShift, "2", "3"), ("1", "3"));
        assert_eq!(values(Style::Windows, Key::AltShift, "2", "2"), ("1", "2"));
        assert_eq!(values(Style::Windows, Key::None, "2", "3"), ("3", "3"));
    }

    #[test]
    fn the_english_style_leaves_a_key_between_languages() {
        assert_eq!(values(Style::English, Key::CtrlShift, "2", "3"), ("1", "2"));
        assert_eq!(values(Style::English, Key::CtrlShift, "1", "2"), ("1", "2"));
        assert_eq!(values(Style::English, Key::AltShift, "1", "2"), ("2", "1"));
        assert_eq!(values(Style::English, Key::None, "2", "2"), ("2", "3"));
    }

    #[test]
    fn what_is_written_reads_back_as_the_key() {
        for style in [Style::Windows, Style::English] {
            for k in [Key::CtrlShift, Key::AltShift, Key::None] {
                for (language, layout) in [("1", "2"), ("2", "3"), ("3", "3"), ("2", "2"), ("1", "1")] {
                    let (a, b) = values(style, k, language, layout);
                    assert_eq!(key(style, a, b), k, "{style:?} {k:?} from {language} {layout}");
                    assert!(a != b || a == "3", "{style:?} {k:?} from {language} {layout}: both {a}");
                }
            }
        }
    }
}
