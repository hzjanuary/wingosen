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

/// Every precomposed Vietnamese letter, lower and upper case.
fn vietnamese_letters() -> impl Iterator<Item = char> {
    let latin1 = "ÀÁÂÃÈÉÊÌÍÒÓÔÕÙÚÝàáâãèéêìíòóôõùúý".chars();
    let extra = "ĂăĐđĨĩŨũƠơƯư".chars();
    latin1.chain(extra).chain((0x1EA0..=0x1EF9).filter_map(char::from_u32))
}

/// Whether `text` holds a Vietnamese letter that the source charset never
/// writes, so it is not text in that charset: Unicode text converted "from
/// TCVN3" would be broken, as some Unicode letters are TCVN3 codes ("xã"
/// would become "xó"). A combining mark says Unicode too: the 8-bit
/// charsets, Windows 1258 included, read as text never hold one. False for
/// a Unicode source.
pub fn not_in_source(text: &str, settings: &ConvertSettings) -> bool {
    if settings.from.starts_with("Unicode") {
        return false;
    }
    if text.chars().any(|c| MARKS.contains(&c)) {
        return true;
    }
    let letters: String = vietnamese_letters().collect();
    let Some(written) = convert_text(&letters, "Unicode", &settings.from, LetterCase::Keep, false) else {
        return false;
    };
    text.chars().any(|c| letters.contains(c) && !written.contains(c))
}

/// The combining marks of Vietnamese: the five tones (grave and acute also
/// in their old tone-mark forms), circumflex, breve, horn.
const MARKS: [char; 10] =
    ['\u{300}', '\u{301}', '\u{303}', '\u{309}', '\u{323}', '\u{340}', '\u{341}', '\u{302}', '\u{306}', '\u{31B}'];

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

/// ConvertHotkey: the key that converts the text selected in an app, off
/// unless chosen, as on Linux.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConvertKey {
    /// Ctrl+Shift+F9, UniKey's quick conversion key.
    CtrlShiftF9,
    CtrlAltF9,
}

impl ConvertKey {
    pub fn label(self) -> &'static str {
        match self {
            ConvertKey::CtrlShiftF9 => "Ctrl+Shift+F9",
            ConvertKey::CtrlAltF9 => "Ctrl+Alt+F9",
        }
    }
}

/// The ConvertHotkey setting: off (also when unset or unknown),
/// ctrl+shift+f9 or ctrl+alt+f9. Case is ignored.
pub fn convert_key(value: Option<&str>) -> Option<ConvertKey> {
    match value?.to_ascii_lowercase().as_str() {
        "ctrl+shift+f9" => Some(ConvertKey::CtrlShiftF9),
        "ctrl+alt+f9" => Some(ConvertKey::CtrlAltF9),
        _ => None,
    }
}

/// Why the key converted nothing, as the corner notice says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConvertMiss {
    /// The keys stayed down too long to send Ctrl+C.
    KeysHeld,
    /// Ctrl+C changed nothing: no selection, or an app that does not copy.
    NothingCopied,
    /// What was copied holds no text.
    NotText,
    /// Converting left the text as it was.
    Unchanged { from: String },
    /// The text has letters the source charset never writes: likely Unicode.
    NotInSource { from: String },
    /// The clipboard stayed busy with another program.
    ClipboardBusy,
    /// The clipboard holds more than can be kept to give back.
    ClipboardTooBig,
    /// The keys could not be sent to the app.
    KeysNotSent,
    /// Another window or field took the keys before the paste.
    FocusMoved,
}

impl ConvertMiss {
    pub fn message(&self) -> String {
        match self {
            ConvertMiss::KeysHeld => "Thả hết phím ra rồi bấm lại phím chuyển mã.".into(),
            ConvertMiss::NothingCopied => {
                "Chưa chọn chữ nào, hoặc app này không cho chép chữ. Bôi đen đoạn cần chuyển rồi bấm lại phím.".into()
            }
            ConvertMiss::NotText => "Đoạn đã chọn không có chữ.".into(),
            ConvertMiss::Unchanged { from } => format!(
                "Đoạn này không có chữ {from}. Có thể chữ đã đúng bảng mã, hoặc cần chọn bảng mã khác trong Cài đặt › Chuyển mã."
            ),
            ConvertMiss::NotInSource { from } => format!(
                "Đoạn này có vẻ đã là chữ Unicode, không phải {from}, nên Ngó Sen để nguyên. Cần chuyển bảng mã khác thì chọn trong Cài đặt › Chuyển mã."
            ),
            ConvertMiss::ClipboardBusy => "App khác đang giữ clipboard. Thử lại sau giây lát.".into(),
            ConvertMiss::ClipboardTooBig => {
                "Clipboard đang giữ thứ quá lớn, Ngó Sen không cất hộ được nên chưa chuyển. Chép một đoạn chữ nhỏ bất kỳ rồi thử lại.".into()
            }
            ConvertMiss::KeysNotSent => "Windows không cho gửi phím vào app này, thường vì app chạy với quyền quản trị.".into(),
            ConvertMiss::FocusMoved => "Con trỏ đã sang ô khác trước khi kịp dán. Bôi đen lại rồi bấm phím.".into(),
        }
    }
}

/// Whether an app's custom clipboard data says the copy had no selection:
/// VS Code (and editors built on it) copies the whole line then, which the
/// key would paste back as a second line. `custom` is the clipboard format
/// "Chromium Web Custom MIME Data Format", holding UTF-16 text.
pub fn copied_without_selection(custom: &[u8]) -> bool {
    let units: Vec<u16> = custom.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let text = String::from_utf16_lossy(&units);
    text.contains("\"isFromEmptySelection\":true")
}

#[cfg(test)]
mod key_tests {
    use super::*;

    #[test]
    fn convert_key_is_off_unless_chosen() {
        assert_eq!(convert_key(None), None);
        assert_eq!(convert_key(Some("off")), None);
        assert_eq!(convert_key(Some("Ctrl+Shift+F9")), Some(ConvertKey::CtrlShiftF9));
        assert_eq!(convert_key(Some("ctrl+alt+f9")), Some(ConvertKey::CtrlAltF9));
        assert_eq!(convert_key(Some("f9")), None);
    }

    #[test]
    fn unicode_text_is_not_tcvn3() {
        let s = ConvertSettings::default();
        assert!(not_in_source("Cộng hoà xã hội", &s));
        assert!(!not_in_source("Céng hoµ x· héi", &s));
        // Letters both write stay ambiguous: converted as asked.
        assert!(!not_in_source("xã", &s));
        let unicode = convert_settings(Some("Unicode"), Some("TCVN3 (ABC)"), None, None);
        assert!(!not_in_source("Cộng", &unicode));
    }

    #[test]
    fn tone_marks_written_apart_are_not_tcvn3() {
        let s = ConvertSettings::default();
        // "xã hội" with the dot below and circumflex written apart.
        assert!(not_in_source("xã ho\u{323}\u{302}i", &s));
        assert!(not_in_source("xã ho\u{340}a", &s));
        // Windows 1258 writes marks apart as bytes, not as Unicode marks.
        let to_cp1258 = convert_settings(Some("Unicode"), Some("Windows 1258 codepage"), None, None);
        let written = convert("Cộng hoà xã hội", &to_cp1258).unwrap();
        let cp1258 = convert_settings(Some("Windows 1258 codepage"), None, None, None);
        assert!(!not_in_source(&written, &cp1258));
    }

    #[test]
    fn every_8bit_source_writes_its_own_letters() {
        for from in ["TCVN3 (ABC)", "VNI Windows", "VISCII", "VPS", "Windows 1258 codepage"] {
            let s = convert_settings(Some(from), None, None, None);
            let own = convert_text("Cộng hoà xã hội chủ nghĩa", "Unicode", from, LetterCase::Keep, false).unwrap();
            assert!(!not_in_source(&own, &s), "{from}");
        }
    }

    #[test]
    fn vscode_line_copy_is_no_selection() {
        let utf16 = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        let mut data = vec![0x20, 0, 0, 0];
        data.extend(utf16(r#"{"version":1,"isFromEmptySelection":true,"multicursorText":null}"#));
        assert!(copied_without_selection(&data));
        let picked = utf16(r#"{"version":1,"isFromEmptySelection":false}"#);
        assert!(!copied_without_selection(&picked));
        assert!(!copied_without_selection(&[]));
    }

    #[test]
    fn unchanged_names_the_charset() {
        let m = ConvertMiss::Unchanged { from: "TCVN3 (ABC)".into() };
        assert!(m.message().contains("TCVN3 (ABC)"));
    }
}
