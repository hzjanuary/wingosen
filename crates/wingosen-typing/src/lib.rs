//! Tracks the word left of the caret and decides what the text service does
//! with a letter key. The document is the source of truth: the host reports
//! the word before the caret after every edit (`sync`), and this type keeps the
//! engine in step with it.

use bamboo_core::{Engine, InputMethod, Mode};

/// Longest word the engine can hold (its transformation buffer).
pub const MAX_WORD_CHARS: usize = 32;

pub struct Word {
    engine: Engine,
    /// Text of the current word as it stands before the caret.
    shown: String,
}

impl Default for Word {
    fn default() -> Self {
        Self::new()
    }
}

impl Word {
    pub fn new() -> Self {
        Self { engine: Engine::new(InputMethod::telex()), shown: String::new() }
    }

    /// The word the tracker believes is before the caret.
    pub fn shown(&self) -> &str {
        &self.shown
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.shown.clear();
    }

    /// Whether typing `ch` would change the word beyond appending `ch`.
    /// When false the key can go to the app untouched.
    pub fn would_change(&mut self, ch: char) -> bool {
        self.engine.process_key(ch, Mode::Vietnamese);
        let changed = !is_append(&self.shown, self.engine.output_str(), ch);
        self.engine.undo_last_key();
        changed
    }

    /// Brings the engine in step with `before`, the word now left of the caret.
    pub fn sync(&mut self, before: &str) {
        if before == self.shown {
            return;
        }
        if let Some(ch) = single_appended(&self.shown, before) {
            self.engine.process_key(ch, Mode::Vietnamese);
            if self.engine.output_str() == before {
                self.shown.push(ch);
                return;
            }
        }
        if before.is_empty() {
            self.reset();
        } else {
            self.engine.rebuild_from_text(before);
            self.shown.clear();
            self.shown.push_str(before);
        }
    }

    /// Types `ch` after `before` (the word left of the caret) and returns the
    /// new word that should replace `before`.
    pub fn type_key(&mut self, ch: char, before: &str) -> &str {
        self.sync(before);
        self.engine.process_key(ch, Mode::Vietnamese);
        self.shown.clear();
        self.shown.push_str(self.engine.output_str());
        &self.shown
    }
}

/// Text typed into a console since its caret last moved in a way the input
/// method cannot follow. Consoles hand text to the shell and drop it from
/// the TSF context, so this is the only record of the word before the caret.
#[derive(Default)]
pub struct ConsoleTail {
    text: String,
}

impl ConsoleTail {
    /// Enough for the word before the caret and a few characters before it.
    const MAX_CHARS: usize = 2 * MAX_WORD_CHARS;

    /// The word before the caret, empty when there is none or it is too long.
    pub fn word(&self) -> &str {
        trailing_word(&self.text).unwrap_or("")
    }

    /// The console typed `c` itself. A character that is not a letter only
    /// matters as a word boundary.
    pub fn push(&mut self, c: char) {
        self.text.push(c);
        let extra = self.text.chars().count().saturating_sub(Self::MAX_CHARS);
        if extra > 0 {
            let cut = self.text.char_indices().nth(extra).map_or(self.text.len(), |(i, _)| i);
            self.text.drain(..cut);
        }
    }

    pub fn back(&mut self) {
        self.text.pop();
    }

    pub fn reset(&mut self) {
        self.text.clear();
    }

    /// The word before the caret was rewritten to `new`.
    pub fn replace_word(&mut self, new: &str) {
        let keep = self.text.len() - self.word().len();
        self.text.truncate(keep);
        self.text.push_str(new);
    }
}

/// What to send a console to turn `old` into `new`: one DEL per character
/// to remove, then the new tail. Consoles turn DEL into Backspace; 0x08
/// would arrive as Ctrl+Backspace, which deletes a whole word.
pub fn console_rewrite(old: &str, new: &str) -> String {
    let (dels, tail) = suffix_edit(old, new);
    let mut out = "\u{7f}".repeat(dels);
    out.push_str(tail);
    out
}

fn is_append(shown: &str, out: &str, ch: char) -> bool {
    out.len() == shown.len() + ch.len_utf8() && out.starts_with(shown) && out.ends_with(ch)
}

fn single_appended(shown: &str, before: &str) -> Option<char> {
    let rest = before.strip_prefix(shown)?;
    let mut it = rest.chars();
    let ch = it.next()?;
    it.next().is_none().then_some(ch)
}

/// Letters the tracker treats as part of a word.
pub fn is_word_char(c: char) -> bool {
    c.is_alphabetic()
}

/// The trailing word of `text` (letters only, at most [`MAX_WORD_CHARS`]).
/// Returns `None` when the run of letters is longer than that, since the
/// engine could not hold it.
pub fn trailing_word(text: &str) -> Option<&str> {
    let mut start = text.len();
    let mut count = 0;
    for (i, c) in text.char_indices().rev() {
        if !is_word_char(c) {
            break;
        }
        count += 1;
        if count > MAX_WORD_CHARS {
            return None;
        }
        start = i;
    }
    Some(&text[start..])
}

/// Minimal edit turning `old` into `new`: how many trailing chars of `old` to
/// replace, and with what. Keeps the shared prefix untouched so the app
/// redraws as little as possible.
pub fn suffix_edit<'a>(old: &str, new: &'a str) -> (usize, &'a str) {
    let mut prefix = 0;
    for ((i, a), b) in old.char_indices().zip(new.chars()) {
        if a != b {
            break;
        }
        prefix = i + a.len_utf8();
    }
    (old[prefix..].chars().count(), &new[prefix..])
}

/// Vowels with each tone, in Telex tone-key order: none, s, f, r, x, j.
const TONED: [(&str, &str); 12] = [
    ("aáàảãạ", "a"),
    ("ăắằẳẵặ", "aw"),
    ("âấầẩẫậ", "aa"),
    ("eéèẻẽẹ", "e"),
    ("êếềểễệ", "ee"),
    ("iíìỉĩị", "i"),
    ("oóòỏõọ", "o"),
    ("ôốồổỗộ", "oo"),
    ("ơớờởỡợ", "ow"),
    ("uúùủũụ", "u"),
    ("ưứừửữự", "uw"),
    ("yýỳỷỹỵ", "y"),
];
const TONE_KEYS: [char; 6] = [' ', 's', 'f', 'r', 'x', 'j'];

/// Telex keys that type `word`: marks inline, the tone key last. Used to
/// type a word again from scratch. `None` for anything but Vietnamese
/// letters, or more than one tone.
pub fn telex_keys(word: &str) -> Option<String> {
    let mut keys = String::new();
    let mut tone = None;
    for c in word.chars() {
        let lower = c.to_lowercase().next()?;
        let upper = c != lower;
        let (base, t) = if lower == 'đ' {
            ("dd", 0)
        } else if lower.is_ascii_lowercase() {
            (&*lower.to_string(), 0)
        } else {
            TONED.iter().find_map(|(set, base)| set.chars().position(|v| v == lower).map(|t| (*base, t)))?
        };
        if t > 0 {
            if tone.is_some() {
                return None;
            }
            tone = Some(TONE_KEYS[t]);
        }
        if upper {
            keys.extend(base.chars().map(|k| k.to_ascii_uppercase()));
        } else {
            keys.push_str(base);
        }
    }
    keys.extend(tone);
    Some(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telex_keys_type_the_word_back() {
        for word in ["người", "chào", "tiê", "Việt", "đường", "được", "ĐI", "khỏe", "quả", "ban", "Tôi", "gõ"] {
            let keys = telex_keys(word).unwrap_or_else(|| panic!("no keys for {word}"));
            let mut w = Word::new();
            let mut shown = String::new();
            for k in keys.chars() {
                shown = w.type_key(k, &shown).to_string();
            }
            assert_eq!(shown, word, "keys {keys}");
        }
    }

    #[test]
    fn telex_keys_refuse_what_is_not_a_word() {
        assert_eq!(telex_keys("a1"), None);
        assert_eq!(telex_keys("ầá"), None);
    }

    /// Types `keys` the way the host does: plain keys reach the document and
    /// are picked up by `sync`, changing keys go through `type_key`.
    fn type_through_host(keys: &str) -> String {
        let mut w = Word::new();
        let mut doc = String::new();
        for ch in keys.chars() {
            if ch == ' ' {
                doc.push(' ');
                w.sync(trailing_word(&doc).unwrap());
                continue;
            }
            let before = trailing_word(&doc).unwrap().to_string();
            if w.would_change(ch) {
                let new = w.type_key(ch, &before).to_string();
                doc.truncate(doc.len() - before.len());
                doc.push_str(&new);
            } else {
                doc.push(ch);
            }
            w.sync(trailing_word(&doc).unwrap());
        }
        doc
    }

    fn type_with_engine(keys: &str) -> String {
        let mut e = Engine::new(InputMethod::telex());
        let mut out = String::new();
        for word in keys.split(' ') {
            e.reset();
            for ch in word.chars() {
                e.process_key(ch, Mode::Vietnamese);
            }
            if !out.is_empty() || keys.starts_with(' ') {
                out.push(' ');
            }
            out.push_str(e.output_str());
        }
        out
    }

    #[test]
    fn host_flow_matches_plain_engine() {
        let cases = [
            "vieetj", "tieesng", "dduowcj", "nguowif", "khoong", "chuaw", "thuwr", "hoaf",
            "quas", "giaf", "mootj", "truwowngf", "xin chaof caacs banj", "test", "office",
            "aaa", "ass", "dd", "ddd", "uow", "thuow", "ruowifo", "Vieetj Nam", "DDUWOWNGF",
        ];
        for keys in cases {
            assert_eq!(type_through_host(keys), type_with_engine(keys), "keys: {keys}");
        }
    }

    #[test]
    fn would_change_leaves_engine_untouched() {
        // Probing every letter before each real key must not alter the result.
        for keys in ["vieetj", "dduowcj", "truwowngf", "khoong", "aaas", "thuowr", "office"] {
            let mut probed = Word::new();
            let mut plain = Word::new();
            let mut doc = String::new();
            for ch in keys.chars() {
                for probe in 'a'..='z' {
                    probed.would_change(probe);
                }
                let before = doc.clone();
                let a = probed.type_key(ch, &before).to_string();
                let b = plain.type_key(ch, &before).to_string();
                assert_eq!(a, b, "keys: {keys}, at {ch}");
                doc = a;
            }
        }
    }

    #[test]
    fn plain_letters_do_not_change() {
        let mut w = Word::new();
        assert!(!w.would_change('v'));
        w.sync("v");
        assert!(!w.would_change('i'));
        w.sync("vi");
        assert!(!w.would_change('e'));
        w.sync("vie");
        assert!(w.would_change('e'));
    }

    #[test]
    fn tone_after_caret_moved_to_old_word() {
        // Caret placed after an existing "viêt": the next tone key fixes it.
        let mut w = Word::new();
        w.sync("abc");
        assert_eq!(w.type_key('j', "viêt"), "việt");
        assert_eq!(w.type_key('s', "ban"), "bán");
    }

    #[test]
    fn backspace_then_tone() {
        let mut w = Word::new();
        w.sync("v");
        w.sync("vi");
        w.sync("vie");
        assert_eq!(w.type_key('e', "vie"), "viê");
        w.sync("viêt");
        w.sync("viê"); // backspace
        w.sync("viêt");
        assert_eq!(w.type_key('j', "viêt"), "việt");
    }

    #[test]
    fn trailing_word_rules() {
        assert_eq!(trailing_word("xin chào"), Some("chào"));
        assert_eq!(trailing_word("abc "), Some(""));
        assert_eq!(trailing_word("a.b"), Some("b"));
        assert_eq!(trailing_word(&"a".repeat(33)), None);
        assert_eq!(trailing_word(&"a".repeat(32)), Some("a".repeat(32).as_str()));
    }

    #[test]
    fn console_rewrite_uses_del() {
        assert_eq!(console_rewrite("viêt", "việt"), "\u{7f}\u{7f}ệt");
        assert_eq!(console_rewrite("dd", "đ"), "\u{7f}\u{7f}đ");
        assert_eq!(console_rewrite("", "a"), "a");
        // 0x08 would reach the shell as Ctrl+Backspace (delete word).
        assert!(!console_rewrite("ab", "ác").contains('\u{8}'));
    }

    /// Types `keys` into a console the way the text service does: letters
    /// that change the word are rewritten, every other key goes through.
    fn console_type(tail: &mut ConsoleTail, w: &mut Word, keys: &[&str]) {
        for k in keys {
            if *k == "BS" {
                tail.back();
                continue;
            }
            for ch in k.chars() {
                if !ch.is_alphabetic() {
                    tail.push(ch);
                    continue;
                }
                let old = tail.word().to_owned();
                w.sync(&old);
                if w.would_change(ch) {
                    let new = w.type_key(ch, &old).to_owned();
                    tail.replace_word(&new);
                } else {
                    tail.push(ch);
                }
            }
        }
    }

    #[test]
    fn console_tail_follows_words() {
        let (mut tail, mut w) = (ConsoleTail::default(), Word::new());
        console_type(&mut tail, &mut w, &["vieet nguwowif"]);
        assert_eq!(tail.text, "viêt người");
        assert_eq!(tail.word(), "người");
    }

    #[test]
    fn console_tail_keeps_the_word_across_space_and_backspace() {
        let (mut tail, mut w) = (ConsoleTail::default(), Word::new());
        console_type(&mut tail, &mut w, &["vieet ", "BS", "j"]);
        assert_eq!(tail.text, "việt");
    }

    #[test]
    fn console_tail_stays_bounded() {
        let mut tail = ConsoleTail::default();
        for _ in 0..200 {
            tail.push('a');
        }
        assert_eq!(tail.text.chars().count(), ConsoleTail::MAX_CHARS);
        assert_eq!(tail.word(), "");
        tail.reset();
        assert_eq!(tail.word(), "");
    }

    #[test]
    fn suffix_edit_keeps_prefix() {
        assert_eq!(suffix_edit("viêt", "việt"), (2, "ệt"));
        assert_eq!(suffix_edit("vie", "viê"), (1, "ê"));
        assert_eq!(suffix_edit("dd", "đ"), (2, "đ"));
        assert_eq!(suffix_edit("", "a"), (0, "a"));
    }
}
