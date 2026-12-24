//! The user's own key for switching between Vietnamese and English: a chord
//! the tray program asks Windows to hold (`RegisterHotKey`). Windows' own
//! switch keys (Ctrl+Shift, Alt+Shift) are not chords of this kind and stay
//! with Windows.
//!
//! Saved beside the settings as text, `ctrl+alt+z`.

/// A chord: modifiers and one key, by its Windows virtual-key code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub key: u16,
}

/// Why a chord is not taken.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused {
    /// No Ctrl or Alt held: the key alone, or with Shift, is a letter typed.
    NoModifier,
    /// Windows keeps the chords with the Windows key for itself.
    WindowsKey,
    /// Every app needs it (copy, paste, switching windows…); the text names what it does.
    Universal(&'static str),
    /// Ngó Sen's own key for converting the selection.
    Ours,
    /// Not a key this can name.
    Unknown,
}

/// What a chord that is taken also does somewhere well known.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clash {
    /// The in-game overlay of NVIDIA's app.
    Nvidia,
    /// Suggestions in code editors, a whole column in Excel, plain formatting in Word.
    Suggestions,
    /// The terminal of VS Code.
    EditorTerminal,
    /// Quick fixes in code editors.
    QuickFix,
    /// Comments in code editors.
    Comment,
    /// Today's date in Excel.
    ExcelDate,
    /// Alt and a letter opens a menu in many apps.
    Menu,
}

const NAMED: &[(&str, u16)] = &[
    ("space", 0x20),
    ("tab", 0x09),
    ("esc", 0x1B),
    ("del", 0x2E),
    ("`", 0xC0),
    ("-", 0xBD),
    ("=", 0xBB),
    ("[", 0xDB),
    ("]", 0xDD),
    ("\\", 0xDC),
    (";", 0xBA),
    ("'", 0xDE),
    (",", 0xBC),
    (".", 0xBE),
    ("/", 0xBF),
];

fn key_name(key: u16) -> Option<String> {
    match key {
        0x30..=0x39 | 0x41..=0x5A => Some((key as u8 as char).to_ascii_lowercase().to_string()),
        0x70..=0x87 => Some(format!("f{}", key - 0x6F)),
        _ => NAMED
            .iter()
            .find(|(_, k)| *k == key)
            .map(|(n, _)| n.to_string()),
    }
}

fn key_code(name: &str) -> Option<u16> {
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_digit() || c.is_ascii_lowercase() => {
            Some(c.to_ascii_uppercase() as u16)
        }
        (Some('f'), Some(_)) => name[1..]
            .parse::<u16>()
            .ok()
            .filter(|n| (1..=24).contains(n))
            .map(|n| 0x6F + n),
        _ => NAMED.iter().find(|(n, _)| *n == name).map(|(_, k)| *k),
    }
}

impl Hotkey {
    /// From the saved text; None for anything else, a chord that is refused included.
    pub fn parse(text: &str) -> Option<Hotkey> {
        let mut parts: Vec<&str> = text.split('+').collect();
        // "ctrl++" is not offered: the plus sits on the "=" key.
        let key = key_code(parts.pop()?)?;
        let mut hotkey = Hotkey {
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            key,
        };
        for part in parts {
            let held = match part {
                "ctrl" => &mut hotkey.ctrl,
                "alt" => &mut hotkey.alt,
                "shift" => &mut hotkey.shift,
                "win" => &mut hotkey.win,
                _ => return None,
            };
            if std::mem::replace(held, true) {
                return None;
            }
        }
        hotkey.refused().is_none().then_some(hotkey)
    }

    /// The text to save.
    pub fn saved(&self) -> Option<String> {
        Some(self.joined(&["ctrl", "alt", "shift", "win"], key_name(self.key)?))
    }

    /// As shown to the user: `Ctrl+Alt+Z`.
    pub fn label(&self) -> String {
        let key = key_name(self.key).unwrap_or_else(|| "?".into());
        let key = match key.as_str() {
            "space" => "Space".to_string(),
            "tab" => "Tab".to_string(),
            "esc" => "Esc".to_string(),
            "del" => "Delete".to_string(),
            _ => key.to_uppercase(),
        };
        self.joined(&["Ctrl", "Alt", "Shift", "Win"], key)
    }

    fn joined(&self, names: &[&str; 4], key: String) -> String {
        let held = [self.ctrl, self.alt, self.shift, self.win];
        let mut parts: Vec<&str> = names
            .iter()
            .zip(held)
            .filter(|(_, on)| *on)
            .map(|(n, _)| *n)
            .collect();
        parts.push(&key);
        parts.join("+")
    }

    fn is(&self, ctrl: bool, alt: bool, shift: bool, key: u16) -> bool {
        !self.win && (self.ctrl, self.alt, self.shift, self.key) == (ctrl, alt, shift, key)
    }

    /// Why this chord is not taken, None when it is.
    pub fn refused(&self) -> Option<Refused> {
        if key_name(self.key).is_none() {
            return Some(Refused::Unknown);
        }
        if self.win {
            return Some(Refused::WindowsKey);
        }
        if !self.ctrl && !self.alt {
            return Some(Refused::NoModifier);
        }
        // Chuyển mã's own two.
        if self.key == 0x78
            && (self.is(true, false, true, 0x78) || self.is(true, true, false, 0x78))
        {
            return Some(Refused::Ours);
        }
        let plain_ctrl = self.ctrl && !self.alt && !self.shift;
        let plain_alt = self.alt && !self.ctrl && !self.shift;
        let does = match (self.key as u8 as char, self.key) {
            ('C', _) if plain_ctrl => "sao chép",
            ('V', _) if plain_ctrl => "dán",
            ('X', _) if plain_ctrl => "cắt",
            ('Z', _) if plain_ctrl => "hoàn tác",
            ('Y', _) if plain_ctrl => "làm lại",
            ('A', _) if plain_ctrl => "chọn tất cả",
            ('S', _) if plain_ctrl => "lưu",
            ('F', _) if plain_ctrl => "tìm",
            ('P', _) if plain_ctrl => "in",
            ('N', _) if plain_ctrl => "mở cái mới",
            ('O', _) if plain_ctrl => "mở tệp",
            ('W', _) if plain_ctrl => "đóng thẻ",
            ('T', _) if plain_ctrl => "mở thẻ mới",
            (_, 0x09) if self.alt || self.ctrl => "đổi cửa sổ hoặc thẻ",
            (_, 0x1B) => "đổi cửa sổ hoặc mở menu Start",
            (_, 0x2E) if self.ctrl && self.alt => "mở màn hình bảo mật",
            (_, 0x73) if plain_alt => "đóng cửa sổ",
            (_, 0x20) if plain_alt => "mở menu của cửa sổ",
            _ => return None,
        };
        Some(Refused::Universal(does))
    }

    /// What else this chord is known to do, for a chord that is taken.
    pub fn clash(&self) -> Option<Clash> {
        let plain_ctrl = self.ctrl && !self.alt && !self.shift && !self.win;
        let plain_alt = self.alt && !self.ctrl && !self.shift && !self.win;
        match self.key {
            0x5A if plain_alt => Some(Clash::Nvidia),
            0x20 if plain_ctrl => Some(Clash::Suggestions),
            0xC0 if plain_ctrl => Some(Clash::EditorTerminal),
            0xBE if plain_ctrl => Some(Clash::QuickFix),
            0xBF if plain_ctrl => Some(Clash::Comment),
            0xBA if plain_ctrl => Some(Clash::ExcelDate),
            0x41..=0x5A if plain_alt => Some(Clash::Menu),
            _ => None,
        }
    }
}

/// UniKey's second switch key, offered ready-made.
pub const ALT_Z: Hotkey = Hotkey {
    ctrl: false,
    alt: true,
    shift: false,
    win: false,
    key: 0x5A,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Hotkey {
        Hotkey::parse(text).unwrap_or_else(|| panic!("{text} not taken"))
    }

    #[test]
    fn a_chord_is_saved_as_it_is_read() {
        for text in [
            "alt+z",
            "ctrl+space",
            "ctrl+`",
            "ctrl+alt+f12",
            "ctrl+shift+1",
            "ctrl+\\",
            "alt+shift+/",
        ] {
            assert_eq!(key(text).saved().as_deref(), Some(text));
        }
        assert_eq!(key("alt+z"), ALT_Z);
        assert_eq!(key("ctrl+alt+f12").label(), "Ctrl+Alt+F12");
        assert_eq!(key("ctrl+space").label(), "Ctrl+Space");
        assert_eq!(key("ctrl+`").label(), "Ctrl+`");
    }

    #[test]
    fn text_that_is_no_chord_is_not_read() {
        for text in [
            "",
            "z",
            "ctrl",
            "ctrl+",
            "ctrl+ctrl+z",
            "hyper+z",
            "ctrl+f25",
            "ctrl+f0",
            "ctrl+é",
            "Ctrl+Z",
            "ctrl+zz",
        ] {
            assert_eq!(Hotkey::parse(text), None, "{text}");
        }
    }

    fn refusal(ctrl: bool, alt: bool, shift: bool, win: bool, key: u16) -> Option<Refused> {
        Hotkey {
            ctrl,
            alt,
            shift,
            win,
            key,
        }
        .refused()
    }

    #[test]
    fn chords_that_would_cost_too_much_are_refused() {
        assert_eq!(
            refusal(false, false, false, false, 0x5A),
            Some(Refused::NoModifier)
        );
        assert_eq!(
            refusal(false, false, true, false, 0x5A),
            Some(Refused::NoModifier)
        );
        assert_eq!(
            refusal(true, false, false, true, 0x5A),
            Some(Refused::WindowsKey)
        );
        assert_eq!(
            refusal(true, false, false, false, 0x43),
            Some(Refused::Universal("sao chép"))
        );
        assert_eq!(
            refusal(false, true, false, false, 0x09),
            Some(Refused::Universal("đổi cửa sổ hoặc thẻ"))
        );
        assert_eq!(
            refusal(false, true, false, false, 0x73),
            Some(Refused::Universal("đóng cửa sổ"))
        );
        assert_eq!(refusal(true, false, true, false, 0x78), Some(Refused::Ours));
        assert_eq!(refusal(true, true, false, false, 0x78), Some(Refused::Ours));
        assert_eq!(
            refusal(true, false, false, false, 0x0D),
            Some(Refused::Unknown)
        );
        // With one more modifier they are free: Ctrl+Shift+C is not copy.
        assert_eq!(refusal(true, false, true, false, 0x43), None);
        assert_eq!(refusal(true, false, false, false, 0x78), None);
        // A refused chord in the saved value is not used either.
        assert_eq!(Hotkey::parse("ctrl+c"), None);
        assert_eq!(Hotkey::parse("win+z"), None);
    }

    #[test]
    fn known_clashes_are_named_and_the_rest_is_not() {
        assert_eq!(ALT_Z.clash(), Some(Clash::Nvidia));
        assert_eq!(key("ctrl+space").clash(), Some(Clash::Suggestions));
        assert_eq!(key("ctrl+`").clash(), Some(Clash::EditorTerminal));
        assert_eq!(key("ctrl+.").clash(), Some(Clash::QuickFix));
        assert_eq!(key("ctrl+/").clash(), Some(Clash::Comment));
        assert_eq!(key("ctrl+;").clash(), Some(Clash::ExcelDate));
        assert_eq!(key("alt+q").clash(), Some(Clash::Menu));
        assert_eq!(key("ctrl+alt+z").clash(), None);
        assert_eq!(key("ctrl+shift+space").clash(), None);
    }
}
