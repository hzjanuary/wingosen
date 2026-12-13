//! Quick punctuation, as on Linux and off by default there: a second Space
//! turns the Space before it into ". ", a second hyphen turns the hyphen
//! before it into an em dash. Decided from the keys alone, as on Linux, so
//! four Spaces give ". . ".

/// Which replacements are on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuickOptions {
    pub double_space: bool,
    pub double_hyphen: bool,
}

impl QuickOptions {
    pub fn any(self) -> bool {
        self.double_space || self.double_hyphen
    }
}

/// What a key replaces: `from`, just typed before the caret, becomes `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuickEdit {
    pub from: &'static str,
    pub to: &'static str,
}

const PERIOD: QuickEdit = QuickEdit { from: " ", to: ". " };
const EM_DASH: QuickEdit = QuickEdit { from: "-", to: "\u{2014}" };

/// The last key, when it may start a pair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuickPunct {
    prev: Option<char>,
}

impl QuickPunct {
    /// Follows one key: `typed` is what it types, None for a key that types
    /// nothing or comes with Ctrl, Alt or Win. `literal_hyphen`: the field
    /// takes `--` as typed (terminals, address bars). Some when the key is
    /// the second of a pair: it is then not typed, and the edit replaces
    /// what the first one typed.
    pub fn key(&mut self, typed: Option<char>, options: QuickOptions, literal_hyphen: bool) -> Option<QuickEdit> {
        let pair = match typed {
            Some(' ') if options.double_space => Some((' ', PERIOD)),
            Some('-') if options.double_hyphen && !literal_hyphen => Some(('-', EM_DASH)),
            _ => None,
        };
        let Some((c, edit)) = pair else {
            self.prev = None;
            return None;
        };
        if self.prev == Some(c) {
            // The pair is used up: a third key starts a new one.
            self.prev = None;
            return Some(edit);
        }
        self.prev = Some(c);
        None
    }

    /// Forgets the last key: the caret moved, or the field changed.
    pub fn forget(&mut self) {
        self.prev = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: QuickOptions = QuickOptions { double_space: true, double_hyphen: true };

    fn run(keys: &str, options: QuickOptions, literal: bool) -> String {
        let mut q = QuickPunct::default();
        let mut out = String::new();
        for c in keys.chars() {
            match q.key(Some(c), options, literal) {
                Some(e) => {
                    assert!(out.ends_with(e.from));
                    out.truncate(out.len() - e.from.len());
                    out.push_str(e.to);
                }
                None => out.push(c),
            }
        }
        out
    }

    #[test]
    fn two_spaces_end_a_sentence() {
        assert_eq!(run("xong  roi", ON, false), "xong. roi");
    }

    #[test]
    fn four_spaces_give_two_periods_as_on_linux() {
        assert_eq!(run("a    ", ON, false), "a. . ");
        assert_eq!(run("a   ", ON, false), "a.  ");
    }

    #[test]
    fn two_hyphens_make_an_em_dash() {
        assert_eq!(run("a--b", ON, false), "a\u{2014}b");
        assert_eq!(run("----", ON, false), "\u{2014}\u{2014}");
    }

    #[test]
    fn hyphens_stay_where_the_field_takes_them_as_typed() {
        assert_eq!(run("ls --all", ON, true), "ls --all");
        // Spaces still pair there.
        assert_eq!(run("a  ", ON, true), "a. ");
    }

    #[test]
    fn off_by_default_and_each_on_its_own() {
        assert_eq!(run("a  b--c", QuickOptions::default(), false), "a  b--c");
        let spaces = QuickOptions { double_space: true, double_hyphen: false };
        assert_eq!(run("a  b--c", spaces, false), "a. b--c");
        let hyphens = QuickOptions { double_space: false, double_hyphen: true };
        assert_eq!(run("a  b--c", hyphens, false), "a  b\u{2014}c");
    }

    #[test]
    fn another_key_between_breaks_the_pair() {
        assert_eq!(run("a -", ON, false), "a -");
        assert_eq!(run("a - -", ON, false), "a - -");
        let mut q = QuickPunct::default();
        assert_eq!(q.key(Some(' '), ON, false), None);
        // Ctrl+Space, an arrow: nothing typed.
        assert_eq!(q.key(None, ON, false), None);
        assert_eq!(q.key(Some(' '), ON, false), None);
        q.forget();
        assert_eq!(q.key(Some(' '), ON, false), None);
    }
}
