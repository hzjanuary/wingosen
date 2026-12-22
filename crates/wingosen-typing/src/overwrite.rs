//! Tells when another program rewrites the word being typed, as UniKey, EVKey
//! and OpenKey do from their keyboard hooks: right after a letter come
//! Backspaces, then text no key types.

/// The letter before may be this old: the program acts on the next key, which
/// it keeps for itself.
const LETTER_MS: u64 = 2000;
/// Its text follows its Backspaces at once.
const DELETE_MS: u64 = 500;
/// One rewrite is told of, not each character or word of a run.
const QUIET_MS: u64 = 30_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverwriteKey {
    Letter,
    Backspace,
    /// A character another program sent.
    Foreign,
    Other,
}

#[derive(Default, Debug)]
pub struct Overwrite {
    letter: Option<u64>,
    /// A Backspace since that letter.
    deleted: Option<u64>,
    told: Option<u64>,
}

impl Overwrite {
    /// Takes a key at `now` ms; true when it shows a rewrite to tell of.
    pub fn key(&mut self, key: OverwriteKey, now: u64) -> bool {
        let within = |at: Option<u64>, ms| at.is_some_and(|t| now.saturating_sub(t) <= ms);
        match key {
            OverwriteKey::Letter => (self.letter, self.deleted) = (Some(now), None),
            OverwriteKey::Backspace if within(self.letter, LETTER_MS) => self.deleted = Some(now),
            // OpenKey sends an empty character before its Backspaces.
            OverwriteKey::Foreign if self.deleted.is_none() => {}
            OverwriteKey::Foreign => {
                let rewrote = within(self.deleted, DELETE_MS);
                (self.letter, self.deleted) = (None, None);
                if rewrote && !within(self.told, QUIET_MS) {
                    self.told = Some(now);
                    return true;
                }
            }
            _ => (self.letter, self.deleted) = (None, None),
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::OverwriteKey::*;
    use super::*;

    fn told(keys: &[(OverwriteKey, u64)]) -> usize {
        let mut o = Overwrite::default();
        keys.iter().filter(|&&(k, at)| o.key(k, at)).count()
    }

    #[test]
    fn a_rewrite_from_a_hook_is_told() {
        // UniKey: Backspaces, then the new letters.
        assert_eq!(told(&[(Letter, 0), (Letter, 100), (Backspace, 250), (Foreign, 252), (Foreign, 253)]), 1);
        // OpenKey: an empty character first.
        assert_eq!(told(&[(Letter, 0), (Foreign, 150), (Backspace, 152), (Backspace, 153), (Foreign, 160)]), 1);
    }

    #[test]
    fn typing_and_inserted_text_are_not() {
        assert_eq!(told(&[(Letter, 0), (Backspace, 200), (Letter, 400), (Backspace, 500)]), 0);
        // An emoji picker or a touch keyboard: text with nothing deleted.
        assert_eq!(told(&[(Letter, 0), (Foreign, 100), (Foreign, 101)]), 0);
        // Deleted by hand, text put in later.
        assert_eq!(told(&[(Letter, 0), (Backspace, 200), (Foreign, 900)]), 0);
        // Nothing typed before, or another key since.
        assert_eq!(told(&[(Backspace, 0), (Foreign, 1)]), 0);
        assert_eq!(told(&[(Letter, 0), (Other, 100), (Backspace, 200), (Foreign, 201)]), 0);
        assert_eq!(told(&[(Letter, 0), (Backspace, 3000), (Foreign, 3001)]), 0);
    }

    #[test]
    fn a_run_is_told_once_until_quiet_time_is_over() {
        let word = |at| [(Letter, at), (Backspace, at + 100), (Foreign, at + 101)];
        assert_eq!(told(&[word(0), word(1000), word(20_000)].concat()), 1);
        assert_eq!(told(&[word(0), word(40_000)].concat()), 2);
    }
}
