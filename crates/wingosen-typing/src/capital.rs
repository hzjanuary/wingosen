//! Auto capitalization, as on Linux and off by default there: the first
//! letter after `. ! ?` and a Space, or after Enter, is typed as a capital;
//! so is a letter at the start of the text or of a line, when that option is
//! on and the field shows its text.

/// Which capitals are on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CapitalOptions {
    pub after_punctuation: bool,
    pub start_of_text: bool,
}

impl CapitalOptions {
    pub fn any(self) -> bool {
        self.after_punctuation || self.start_of_text
    }
}

/// The options the settings give. One switch, as on Linux
/// (ngosen/ngosen#1426): AutoCapitalizeAfterPunctuation at 1 turns on both
/// kinds of capitals. CapitalizeStartOfText, the second switch before, at 1
/// does the same, so someone who had only it on keeps capitals; the
/// settings window clears it when the one switch changes.
pub fn capital_options(after_punctuation: Option<u32>, start_of_text: Option<u32>) -> CapitalOptions {
    let on = after_punctuation == Some(1) || start_of_text == Some(1);
    CapitalOptions { after_punctuation: on, start_of_text: on }
}

/// A key as the tracker sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapitalKey {
    /// A key that types this character, with no Ctrl, Alt or Win.
    Typed(char),
    Enter,
    /// A mark the input method takes into the word (VIQR's `.` and `?` after
    /// a word that takes the tone): not a sentence end.
    Composing,
    /// Any other key: an arrow, Backspace, a shortcut, a click.
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capitalizer {
    pending: bool,
    after_mark: bool,
    after_letter: bool,
}

impl Capitalizer {
    /// Follows one key. Some(true) when the key is a lowercase ASCII letter
    /// to type as a capital; Some(false) when it is a letter that starts a
    /// word and the caller should check whether it starts the text or a line
    /// (`start_of_line`) to capitalize it; None otherwise.
    pub fn key(&mut self, key: CapitalKey, options: CapitalOptions) -> Option<bool> {
        if !options.any() {
            *self = Self::default();
            return None;
        }
        let letter = matches!(key, CapitalKey::Typed(c) if c.is_ascii_lowercase());
        let word_start = letter && !self.after_letter;
        self.after_letter = matches!(key, CapitalKey::Typed(c) if c.is_alphabetic()) || key == CapitalKey::Composing;
        let mut answer = None;
        if self.pending {
            if letter {
                answer = Some(true);
                self.pending = false;
            } else if key != CapitalKey::Typed(' ') {
                self.pending = false;
            }
        } else if word_start && options.start_of_text {
            answer = Some(false);
        }
        if !options.after_punctuation {
            return answer;
        }
        match key {
            CapitalKey::Typed('.' | '!' | '?') => self.after_mark = true,
            CapitalKey::Enter => {
                self.pending = true;
                self.after_mark = false;
            }
            CapitalKey::Typed(' ') if self.after_mark => {
                self.pending = true;
                self.after_mark = false;
            }
            _ => self.after_mark = false,
        }
        answer
    }

    /// A sentence was ended for the user (two Spaces gave ". ").
    pub fn sentence_ended(&mut self, options: CapitalOptions) {
        if options.after_punctuation {
            self.pending = true;
            self.after_mark = false;
        }
    }

    /// The caret moved, or the field changed.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

/// Whether `before`, the text before the caret, puts it at the start of the
/// text or of a line: nothing but Spaces and tabs since the last line break.
pub fn start_of_line(before: &str) -> bool {
    let trimmed = before.trim_end_matches([' ', '\t']);
    trimmed.is_empty() || trimmed.ends_with(['\n', '\r', '\u{2029}', '\u{0b}'])
}

#[cfg(test)]
mod tests {
    use super::*;

    const AFTER: CapitalOptions = CapitalOptions { after_punctuation: true, start_of_text: false };

    fn run(keys: &str, options: CapitalOptions) -> String {
        let mut c = Capitalizer::default();
        keys.chars()
            .map(|ch| {
                let key = if ch == '\n' { CapitalKey::Enter } else { CapitalKey::Typed(ch) };
                if c.key(key, options) == Some(true) { ch.to_ascii_uppercase() } else { ch }
            })
            .collect()
    }

    #[test]
    fn after_a_sentence_mark_and_a_space() {
        assert_eq!(run("xong. roi! sao? vay", AFTER), "xong. Roi! Sao? Vay");
        assert_eq!(run("a.  b", AFTER), "a.  B");
    }

    #[test]
    fn after_enter() {
        assert_eq!(run("a\nb\n  c", AFTER), "a\nB\n  C");
    }

    #[test]
    fn not_without_the_space_or_after_other_marks() {
        assert_eq!(run("1.5 lan, a.b; c: d", AFTER), "1.5 lan, a.b; c: d");
        assert_eq!(run("a. 1b", AFTER), "a. 1b");
    }

    #[test]
    fn a_capital_typed_or_another_key_ends_it() {
        assert_eq!(run("a. Bc", AFTER), "a. Bc");
        let mut c = Capitalizer::default();
        c.key(CapitalKey::Typed('.'), AFTER);
        c.key(CapitalKey::Typed(' '), AFTER);
        c.key(CapitalKey::Other, AFTER);
        assert_eq!(c.key(CapitalKey::Typed('b'), AFTER), None);
    }

    #[test]
    fn off_by_default() {
        assert_eq!(run("a. b\nc", CapitalOptions::default()), "a. b\nc");
    }

    #[test]
    fn start_of_text_asks_at_word_starts_only() {
        let opts = CapitalOptions { after_punctuation: false, start_of_text: true };
        let mut c = Capitalizer::default();
        assert_eq!(c.key(CapitalKey::Typed('a'), opts), Some(false));
        assert_eq!(c.key(CapitalKey::Typed('b'), opts), None);
        assert_eq!(c.key(CapitalKey::Typed(' '), opts), None);
        assert_eq!(c.key(CapitalKey::Typed('c'), opts), Some(false));
        // Enter is not a sentence end with only this option on.
        assert_eq!(c.key(CapitalKey::Enter, opts), None);
        assert_eq!(c.key(CapitalKey::Typed('d'), opts), Some(false));
    }

    #[test]
    fn two_spaces_turned_into_a_period_end_a_sentence() {
        let mut c = Capitalizer::default();
        c.key(CapitalKey::Typed('a'), AFTER);
        c.key(CapitalKey::Typed(' '), AFTER);
        c.sentence_ended(AFTER);
        assert_eq!(c.key(CapitalKey::Typed('b'), AFTER), Some(true));
    }

    #[test]
    fn a_tone_mark_is_not_a_sentence_end() {
        let mut c = Capitalizer::default();
        for ch in "ca".chars() {
            c.key(CapitalKey::Typed(ch), AFTER);
        }
        c.key(CapitalKey::Composing, AFTER);
        c.key(CapitalKey::Typed(' '), AFTER);
        assert_eq!(c.key(CapitalKey::Typed('n'), AFTER), None);
    }

    #[test]
    fn line_starts() {
        assert!(start_of_line(""));
        assert!(start_of_line("  \t"));
        assert!(start_of_line("abc\n  "));
        assert!(start_of_line("abc\r"));
        assert!(!start_of_line("abc "));
        assert!(!start_of_line("abc. "));
    }
}
