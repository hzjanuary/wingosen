//! Chuyển mã: text conversion between Vietnamese charsets, with the settings
//! the Linux addon keeps (ConvertFrom, ConvertTo, ConvertCase,
//! ConvertStripDiacritics) and its defaults.

use ngosen_bamboo::typing::{LetterCase, charset_names, convert_text};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConvertSettings {
    pub from: String,
    pub to: String,
    /// ConvertText's letter case: 0 keep, 1 upper, 2 lower, 3 sentence, 4 title.
    pub case: u32,
    pub strip_diacritics: bool,
}

impl Default for ConvertSettings {
    fn default() -> Self {
        Self { from: "TCVN3 (ABC)".into(), to: "Unicode".into(), case: 0, strip_diacritics: false }
    }
}

/// The charset names the core takes, "Unicode" first.
pub fn charsets() -> Vec<String> {
    charset_names()
}

/// The core's spelling of a charset name read in any letter case, as the
/// settings window reads it ("Unicode tổ hợp" has letters beyond ASCII),
/// or `None` for one the core does not know.
pub fn charset(name: &str) -> Option<String> {
    let name = name.to_lowercase();
    charset_names().into_iter().find(|c| c.to_lowercase() == name)
}

/// Settings from the stored values; a missing or unknown one keeps its
/// default, so a bad value never stops conversion.
pub fn convert_settings(from: Option<&str>, to: Option<&str>, case: Option<u32>, strip: Option<u32>) -> ConvertSettings {
    let mut s = ConvertSettings::default();
    if let Some(c) = from.and_then(charset) {
        s.from = c;
    }
    if let Some(c) = to.and_then(charset) {
        s.to = c;
    }
    if let Some(c) = case.filter(|&c| c <= 4) {
        s.case = c;
    }
    s.strip_diacritics = strip == Some(1);
    s
}

/// `text` converted with `settings`; `None` only for a charset the core
/// does not know, which `convert_settings` never returns.
pub fn convert(text: &str, settings: &ConvertSettings) -> Option<String> {
    let case = LetterCase::from_index(settings.case as i32)?;
    convert_text(text, &settings.from, &settings.to, case, settings.strip_diacritics)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_turn_tcvn3_into_unicode() {
        let s = convert_settings(None, None, None, None);
        assert_eq!(convert("Céng hoµ x· héi", &s).as_deref(), Some("Cộng hoà xã hội"));
    }

    #[test]
    fn names_are_read_in_any_case() {
        let s = convert_settings(Some("vni windows"), Some("unicode"), Some(1), Some(1));
        assert_eq!(s.from, "VNI Windows");
        assert_eq!(s.to, "Unicode");
        assert_eq!(convert("Tie\u{e1}ng", &s).as_deref(), Some("TIENG"));
    }

    #[test]
    fn names_beyond_ascii_are_read_in_any_case() {
        assert_eq!(charset("UNICODE TỔ HỢP").as_deref(), Some("Unicode tổ hợp"));
    }

    #[test]
    fn unknown_values_keep_the_defaults() {
        let s = convert_settings(Some("Latin-1"), Some(""), Some(9), Some(2));
        assert_eq!(s, ConvertSettings::default());
    }
}
