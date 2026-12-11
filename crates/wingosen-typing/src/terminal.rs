//! Tells the integrated terminal of a code editor (VS Code and its forks)
//! from the editor's other fields. The terminal is xterm.js: its hidden text
//! field reports only what an input method commits, and the keys xterm.js
//! takes itself (`#`, digits, Backspace) never change it. Windows reports it
//! like any other field of the editor, so each field there counts as a
//! terminal until it shows such a key: words typed as commands are never
//! changed, and a field of the editor may miss a few words' expansions until
//! the first Backspace or punctuation.

/// What a field of a code editor has shown since it got the focus.
#[derive(Debug, Default)]
pub struct TerminalCheck {
    normal: bool,
    /// Text before the caret at the field's last edit.
    last: Option<String>,
    watch: Option<Watch>,
}

/// A key left to the field, and the text before the caret when it went.
#[derive(Debug)]
enum Watch {
    Typed(char, Option<String>),
    Back(String),
}

impl TerminalCheck {
    /// A field just got the focus: nothing is known of it yet.
    pub fn focus(&mut self) {
        *self = Self::default();
    }

    /// Whether the field has shown a key it was given, as no terminal does.
    pub fn normal(&self) -> bool {
        self.normal
    }

    /// A key arrived: what the field did with the previous one is no
    /// longer told apart from the edits this one brings.
    pub fn key(&mut self) {
        self.watch = None;
    }

    /// `ch` was left to the field to type, outside a composition. Space is
    /// not watched: xterm.js lets it into its field.
    pub fn typed(&mut self, ch: char) {
        if !self.normal && ch != ' ' {
            self.watch = Some(Watch::Typed(ch, self.last.clone()));
        }
    }

    /// Backspace was left to the field, outside a composition.
    pub fn back(&mut self) {
        if !self.normal
            && let Some(last) = self.last.clone().filter(|t| !t.is_empty())
        {
            self.watch = Some(Watch::Back(last));
        }
    }

    /// The field reported an edit: `before` is the text before the caret,
    /// `text_after` whether any follows it (xterm.js keeps its caret at the
    /// end). True when this edit showed the field is no terminal.
    pub fn edited(&mut self, before: &str, text_after: bool) -> bool {
        let shows = text_after
            || match &self.watch {
                Some(Watch::Typed(ch, at_key)) => typed_shown(*ch, at_key.as_deref(), before),
                Some(Watch::Back(at_key)) => deleted(at_key, before),
                None => false,
            };
        self.last = Some(before.to_owned());
        if shows {
            self.watch = None;
        }
        let now = shows && !self.normal;
        self.normal |= shows;
        now
    }
}

/// UTF-16 units of text read before the caret at each edit. A read this long
/// may hold only the end of the text.
pub const TERMINAL_READ: usize = 64;

/// Whether `text`, as read, may hold only the end of the text before the caret.
fn cut(text: &str) -> bool {
    text.encode_utf16().count() >= TERMINAL_READ
}

/// `text` without its first character.
fn without_first(text: &str) -> &str {
    let mut c = text.chars();
    c.next();
    c.as_str()
}

/// Whether `before` is `at_key` with `ch` added at the caret: exactly, or,
/// when the read at the key was cut, less the first character the longer
/// text pushed out. A paste, a word committed after the key or a repeated
/// report is not taken for it.
fn typed_shown(ch: char, at_key: Option<&str>, before: &str) -> bool {
    let Some(at_key) = at_key else {
        return before.chars().eq([ch]);
    };
    let Some(kept) = before.strip_suffix(ch) else { return false };
    // When cut, the read lost one UTF-16 unit: half an emoji reads as U+FFFD.
    kept == at_key || cut(at_key) && kept.strip_suffix(without_first(at_key)).is_some_and(|lead| lead.chars().count() <= 1)
}

/// Whether `before` is `at_key` less its last character: exactly, or, when
/// the read at the key was cut, with one more character come into the read.
/// A field emptied by a paste or by Enter is not taken for a Backspace.
fn deleted(at_key: &str, before: &str) -> bool {
    let mut shrunk = at_key.chars();
    shrunk.next_back();
    let shrunk = shrunk.as_str();
    if shrunk.is_empty() {
        return false;
    }
    // When cut, one more unit came into the read, two after an emoji went.
    before == shrunk || cut(at_key) && before.strip_suffix(shrunk).is_some_and(|lead| (1..=2).contains(&lead.chars().count()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_field_counts_as_a_terminal() {
        let mut t = TerminalCheck::default();
        assert!(!t.normal());
        assert!(!t.edited("abc", false));
        assert!(!t.normal());
    }

    #[test]
    fn text_after_the_caret_is_no_terminal() {
        let mut t = TerminalCheck::default();
        assert!(t.edited("", true));
        assert!(t.normal());
        // Shown once is enough.
        assert!(!t.edited("", true));
        assert!(t.normal());
    }

    #[test]
    fn a_typed_key_shown_is_no_terminal() {
        let mut t = TerminalCheck::default();
        t.edited("", false);
        t.key();
        t.typed('#');
        assert!(t.edited("#", false));
    }

    #[test]
    fn a_typed_key_never_shown_stays_a_terminal() {
        let mut t = TerminalCheck::default();
        t.edited("", false);
        t.key();
        t.typed('#');
        // The next key's composition commits a word ending in '#'.
        t.key();
        assert!(!t.edited("ab#", false));
        assert!(!t.normal());
    }

    #[test]
    fn a_typed_key_already_before_the_caret_shows_nothing() {
        let mut t = TerminalCheck::default();
        t.edited("ab#", false);
        t.key();
        t.typed('#');
        assert!(!t.edited("ab#", false));
        assert!(!t.normal());
    }

    #[test]
    fn a_typed_key_counts_without_an_earlier_read() {
        let mut t = TerminalCheck::default();
        t.typed('1');
        assert!(t.edited("1", false));
    }

    #[test]
    fn space_is_not_watched() {
        let mut t = TerminalCheck::default();
        t.edited("ab", false);
        t.key();
        t.typed(' ');
        assert!(!t.edited("ab ", false));
        assert!(!t.normal());
    }

    #[test]
    fn backspace_that_changes_the_text_is_no_terminal() {
        let mut t = TerminalCheck::default();
        t.edited("abc", false);
        t.key();
        t.back();
        // An edit that changes nothing first, then the deletion.
        assert!(!t.edited("abc", false));
        assert!(t.edited("ab", false));
    }

    #[test]
    fn backspace_needs_text_read_before_it() {
        let mut t = TerminalCheck::default();
        t.back();
        assert!(!t.edited("x", false));
        t.edited("", false);
        t.key();
        t.back();
        assert!(!t.edited("y", false));
        assert!(!t.normal());
    }

    #[test]
    fn backspace_watch_ends_at_the_next_key() {
        let mut t = TerminalCheck::default();
        t.edited("abc", false);
        t.key();
        t.back();
        t.key();
        assert!(!t.edited("abcd", false));
        assert!(!t.normal());
    }

    #[test]
    fn a_paste_that_empties_the_field_is_no_backspace() {
        // xterm.js empties its field on a paste: a Backspace it took before
        // must not count.
        let mut t = TerminalCheck::default();
        t.edited("ab ", false);
        t.key();
        t.back();
        assert!(!t.edited("", false));
        assert!(!t.normal());
    }

    #[test]
    fn backspace_counts_on_a_long_text_read_in_part() {
        let long: String = "y".to_owned() + &"x".repeat(60) + "abcd";
        let mut t = TerminalCheck::default();
        t.edited(&long[1..], false);
        t.key();
        t.back();
        // The read starts one character earlier once the last one is gone.
        assert!(t.edited(&long[..long.len() - 1], false));
    }

    #[test]
    fn a_short_read_must_lose_exactly_the_last_character() {
        let mut t = TerminalCheck::default();
        t.edited("abcd", false);
        t.key();
        t.back();
        assert!(!t.edited("zabc", false));
        assert!(!t.normal());
    }

    #[test]
    fn a_cut_read_may_start_with_half_an_emoji() {
        let at = "😀".to_owned() + &"x".repeat(62);
        let mut t = TerminalCheck::default();
        t.edited(&at, false);
        t.key();
        t.typed('#');
        assert!(t.edited(&("\u{FFFD}".to_owned() + &"x".repeat(62) + "#"), false));

        let mut t = TerminalCheck::default();
        let at = "x".repeat(62) + "😀";
        t.edited(&at, false);
        t.key();
        t.back();
        assert!(t.edited(&("ab".to_owned() + &"x".repeat(62)), false));
    }

    #[test]
    fn a_repeated_report_shows_no_typed_key() {
        let mut t = TerminalCheck::default();
        t.edited("##", false);
        t.key();
        t.typed('#');
        assert!(!t.edited("##", false));
        assert!(!t.normal());
    }

    #[test]
    fn a_paste_ending_in_the_typed_key_shows_nothing() {
        let mut t = TerminalCheck::default();
        t.edited("ab", false);
        t.key();
        t.typed('#');
        assert!(!t.edited("abcd#", false));
        assert!(!t.normal());
    }

    #[test]
    fn a_typed_key_counts_on_a_long_text_read_in_part() {
        let long: String = "x".repeat(64);
        let mut t = TerminalCheck::default();
        t.edited(&long, false);
        t.key();
        t.typed('#');
        assert!(t.edited(&(long[1..].to_owned() + "#"), false));
    }

    #[test]
    fn focus_forgets_the_field() {
        let mut t = TerminalCheck::default();
        t.edited("", true);
        t.focus();
        assert!(!t.normal());
        t.back();
        assert!(!t.edited("x", false));
    }
}
