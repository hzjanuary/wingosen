//! A tone key typed with the caret inside a word (`nh|anh` and `s`): the
//! whole word takes the tone, as Ngó Sen on Linux does after a click into a
//! word. Only a change of tone mark counts: a key that would change a letter
//! (`aa`, `w`, `dd`) or leave the word unread is inserted as typed.

use ngosen_bamboo::typing::{Key, Typing};

use crate::{MAX_WORD_CHARS, lists, settings};

/// The vowels with their five tone marks, the base vowel first.
const TONED: [&str; 24] = [
    "aàáảãạ", "ăằắẳẵặ", "âầấẩẫậ", "eèéẻẽẹ", "êềếểễệ", "iìíỉĩị", "oòóỏõọ", "ôồốổỗộ", "ơờớởỡợ", "uùúủũụ",
    "ưừứửữự", "yỳýỷỹỵ", "AÀÁẢÃẠ", "ĂẰẮẲẴẶ", "ÂẦẤẨẪẬ", "EÈÉẺẼẸ", "ÊỀẾỂỄỆ", "IÌÍỈĨỊ", "OÒÓỎÕỌ", "ÔỒỐỔỖỘ",
    "ƠỜỚỞỠỢ", "UÙÚỦŨỤ", "ƯỪỨỬỮỰ", "YỲÝỶỸỴ",
];

fn toneless(c: char) -> char {
    TONED.iter().find(|row| row.contains(c)).and_then(|row| row.chars().next()).unwrap_or(c)
}

/// `word` without its tone mark, letters otherwise as they are.
fn without_tone(word: &str) -> String {
    word.chars().map(toneless).collect()
}

/// The word `key` gives typed onto `word`, when that changes only its tone
/// mark: `nhanh` and `s` give `nhánh`, `nhánh` and `z` give `nhanh`. None
/// for a key the word takes as a letter, a word the engine does not read as
/// written, and output in a legacy charset, whose letters are not one
/// character each. The word is typed in an engine of its own, with no
/// abbreviations or learning, and ended with Space, so a word that Space
/// restores to its keys is not taken either.
pub fn retone_in_word(word: &str, key: char) -> Option<String> {
    if word.is_empty() || word.chars().count() > MAX_WORD_CHARS || !key.is_ascii_alphabetic() {
        return None;
    }
    let settings = settings();
    if settings.output_charset != "Unicode" {
        return None;
    }
    let mut t = Typing::new(&settings, &lists::lists());
    t.rebuild(word);
    // The engine may move the tone mark to the placement set (`hòa` as
    // `hoà`), but not change a letter.
    if t.preedit().chars().count() != word.chars().count() || without_tone(t.preedit()) != without_tone(word) {
        return None;
    }
    t.key(Key::Char(key));
    t.key(Key::Char(' '));
    let mut out = t.take_commit();
    if out.ends_with(' ') {
        out.pop();
    } else {
        // Space was left to the field: the word is what the engine shows.
        out = t.preedit().to_owned();
    }
    (out != word && out.chars().count() == word.chars().count() && without_tone(&out) == without_tone(word)).then_some(out)
}

/// A word retoned in place, kept so that the same key again takes it back
/// and types the letter, as Ngó Sen on Linux does: `nh|anh` and `s` give
/// `nh|ánh`, `s` again gives `nhs|anh`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retoned {
    pub key: char,
    /// The word before the key.
    pub old: String,
    /// The word as the key left it.
    pub new: String,
    /// Characters of the word before the caret.
    pub caret: usize,
}

impl Retoned {
    /// What `key` does to `word`, with `caret` characters before the caret,
    /// right after this retone: the old word with the key's letter at the
    /// caret, or None when that is not this word or key.
    pub fn again(&self, key: char, word: &str, caret: usize) -> Option<String> {
        if !key.eq_ignore_ascii_case(&self.key) || word != self.new || caret != self.caret {
            return None;
        }
        let at = self.old.char_indices().nth(caret).map_or(self.old.len(), |(i, _)| i);
        Some(format!("{}{key}{}", &self.old[..at], &self.old[at..]))
    }
}

/// Clicks as the host counts them, `(watch starts, presses)`: a pair that
/// differs from an earlier one tells that a click may have moved the caret.
pub type Clicks = (u32, u32);

/// Clicks when the host cannot watch them: they match no other.
pub const CLICKS_UNKNOWN: Clicks = (u32::MAX, u32::MAX);

/// Whether the caret was put where it is, by a navigation key or a click,
/// since text was last typed: a tone key inside a word retones it only
/// then. Typed on at the same spot, the letter is meant (`li|t` and `s`
/// for "list").
#[derive(Clone, Debug, Default)]
pub struct CaretGate {
    typed_at: Option<Clicks>,
    /// The word before the caret once that text was typed, when known: a
    /// click that leaves it there (a scroll bar, a title bar) moved nothing.
    typed_word: Option<String>,
}

impl CaretGate {
    /// Text was typed, with `clicks` as they stand and `word` the word it
    /// leaves before the caret, if known.
    pub fn typed(&mut self, clicks: Clicks, word: Option<String>) {
        self.typed_at = Some(clicks);
        self.typed_word = word;
    }

    /// The word typing left before the caret, learned after `typed`.
    pub fn typed_word_is(&mut self, word: &str) {
        if self.typed_at.is_some() {
            self.typed_word = Some(word.to_owned());
        }
    }

    /// A key moved the caret.
    pub fn moved(&mut self) {
        self.typed_at = None;
        self.typed_word = None;
    }

    /// Whether the caret may have been placed, before the text is read: a
    /// key moved it, or a click came since text was typed.
    pub fn may_be_placed(&self, now: Clicks) -> bool {
        match self.typed_at {
            None => true,
            // A watch started again may have missed a click: unknown.
            Some(at) => at != CLICKS_UNKNOWN && now != CLICKS_UNKNOWN && now.0 == at.0 && now.1 != at.1,
        }
    }

    /// Whether the caret was placed, with `now` the clicks as they stand and
    /// `before` the word before the caret now.
    pub fn placed(&self, now: Clicks, before: &str) -> bool {
        self.may_be_placed(now) && (self.typed_at.is_none() || self.typed_word.as_deref() != Some(before))
    }
}

/// Whether the key with virtual-key code `vk`, with Ctrl and Shift as held,
/// changes the text at the caret without typing it: Ctrl+V, X, Y, Z,
/// Shift+Insert and Delete. Text written there is typed, as by a letter.
pub fn shortcut_edits(vk: usize, ctrl: bool, shift: bool) -> bool {
    match vk {
        0x56 | 0x58 | 0x59 | 0x5A => ctrl,
        0x2D => shift && !ctrl,
        0x2E => true,
        _ => false,
    }
}

/// Whether the key with virtual-key code `vk` moves the caret, whatever the
/// modifiers: Page Up/Down, End, Home and the arrows. Shortcuts such as
/// Ctrl+C leave it where it is.
pub fn moves_caret(vk: usize) -> bool {
    (0x21..=0x28).contains(&vk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_key_retones_the_word() {
        assert_eq!(retone_in_word("nhanh", 's').as_deref(), Some("nhánh"));
        assert_eq!(retone_in_word("tôi", 'j').as_deref(), Some("tội"));
        assert_eq!(retone_in_word("lam", 'f').as_deref(), Some("làm"));
        // Space ends the word, and a word that is not one goes back to its keys.
        assert_eq!(retone_in_word("toi", 'j'), None);
        assert_eq!(retone_in_word("viêt", 'j').as_deref(), Some("việt"));
        assert_eq!(retone_in_word("NHANH", 'S').as_deref(), Some("NHÁNH"));
        assert_eq!(retone_in_word("Nhanh", 's').as_deref(), Some("Nhánh"));
        assert_eq!(retone_in_word("đang", 'f').as_deref(), Some("đàng"));
    }

    #[test]
    fn another_tone_replaces_the_one_there() {
        assert_eq!(retone_in_word("nhánh", 'f').as_deref(), Some("nhành"));
        assert_eq!(retone_in_word("nhánh", 'z').as_deref(), Some("nhanh"));
    }

    #[test]
    fn keys_that_change_letters_are_letters() {
        for (word, key) in [("nhanh", 'a'), ("nhanh", 'w'), ("dang", 'd'), ("tieng", 'e'), ("nhanh", 'z'), ("nhanh", 'k')] {
            assert_eq!(retone_in_word(word, key), None, "{word} + {key}");
        }
    }

    #[test]
    fn the_same_tone_again_is_a_letter() {
        assert_eq!(retone_in_word("nhánh", 's'), None);
    }

    #[test]
    fn words_that_are_not_vietnamese_stay() {
        for word in ["test", "nhsanh", "abc", "string"] {
            assert_eq!(retone_in_word(word, 's'), None, "{word}");
        }
    }

    #[test]
    fn non_letters_never_retone() {
        assert_eq!(retone_in_word("nhanh", '1'), None);
        assert_eq!(retone_in_word("", 's'), None);
    }

    #[test]
    fn tones_are_read_off_each_vowel() {
        assert_eq!(without_tone("Nhánh Việt ĐƯỢC"), "Nhanh Viêt ĐƯƠC");
    }

    #[test]
    fn a_caret_move_opens_the_gate() {
        let mut g = CaretGate::default();
        assert!(g.placed((1, 0), "li"), "nothing typed yet");
        g.typed((1, 0), None);
        assert!(!g.placed((1, 0), "li"), "typed on at the same spot");
        assert!(g.placed((1, 1), "li"), "a click since");
        assert!(!g.placed((2, 1), "li"), "the watch started again: a click may be missed");
        assert!(!g.placed(CLICKS_UNKNOWN, "li"));
        g.moved();
        assert!(g.placed((1, 0), "li"));
        g.typed(CLICKS_UNKNOWN, None);
        assert!(!g.placed((1, 1), "li"), "clicks not watched when typed");
    }

    #[test]
    fn a_click_that_leaves_the_word_moved_nothing() {
        let mut g = CaretGate::default();
        g.typed((1, 0), Some("nha".into()));
        assert!(!g.placed((1, 1), "nha"), "a scroll bar click");
        assert!(g.placed((1, 1), "nh"), "a click one letter back");
        g.typed((1, 1), None);
        g.typed_word_is("li");
        assert!(!g.placed((1, 2), "li"));
        g.moved();
        g.typed_word_is("li");
        assert!(g.placed((1, 2), "li"), "a key move is a move");
    }

    #[test]
    fn only_navigation_keys_move_the_caret() {
        for vk in [0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28] {
            assert!(moves_caret(vk), "{vk:#x}");
        }
        // C (Ctrl+C), Escape, Delete, Enter, Tab, F5.
        for vk in [0x43, 0x1B, 0x2E, 0x0D, 0x09, 0x74] {
            assert!(!moves_caret(vk), "{vk:#x}");
        }
    }

    #[test]
    fn editing_shortcuts_type() {
        for vk in [0x56, 0x58, 0x59, 0x5A] {
            assert!(shortcut_edits(vk, true, false), "Ctrl+{vk:#x}");
            assert!(!shortcut_edits(vk, false, true), "Shift+{vk:#x} types a capital");
        }
        assert!(shortcut_edits(0x2D, false, true), "Shift+Insert");
        assert!(!shortcut_edits(0x2D, true, false), "Ctrl+Insert copies");
        assert!(shortcut_edits(0x2E, false, false), "Delete");
        // C (Ctrl+C), A (Ctrl+A), F (Ctrl+F).
        for vk in [0x43, 0x41, 0x46] {
            assert!(!shortcut_edits(vk, true, false), "{vk:#x}");
        }
    }

    #[test]
    fn either_tone_placement_is_read() {
        // Telex settings place the mark old or new; the word is read either way.
        let got = retone_in_word("hòa", 's');
        assert!(matches!(got.as_deref(), Some("hóa" | "hoá")), "{got:?}");
        let got = retone_in_word("hoà", 's');
        assert!(matches!(got.as_deref(), Some("hóa" | "hoá")), "{got:?}");
    }

    #[test]
    fn the_same_key_again_takes_the_tone_back() {
        let r = Retoned { key: 's', old: "nhanh".into(), new: "nhánh".into(), caret: 2 };
        assert_eq!(r.again('s', "nhánh", 2).as_deref(), Some("nhsanh"));
        assert_eq!(r.again('S', "nhánh", 2).as_deref(), Some("nhSanh"));
        assert_eq!(r.again('f', "nhánh", 2), None);
        assert_eq!(r.again('s', "nhánh", 3), None);
        assert_eq!(r.again('s', "nhành", 2), None);
        let end = Retoned { key: 'j', old: "toi".into(), new: "tọi".into(), caret: 3 };
        assert_eq!(end.again('j', "tọi", 3).as_deref(), Some("toij"));
    }
}
