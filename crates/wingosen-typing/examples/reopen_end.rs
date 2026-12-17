//! What Linux does: a word ended by Space, then Backspace into it
//! (reopen_committed), then one more key.
use ngosen_bamboo::typing::{Key, Settings, Typing};

fn main() {
    for (keys, more) in [("vieet", 'j'), ("isue", 'x'), ("tuans", 'x'), ("vieetj", 's')] {
        let mut t = Typing::new(&Settings::default(), &wingosen_typing::lists());
        for c in keys.chars() {
            t.key(Key::Char(c));
        }
        t.key(Key::Char(' '));
        let commit = t.take_commit();
        let word = commit.trim_end().to_owned();
        t.reopen_committed(&word);
        let reopened = t.preedit().to_owned();
        t.key(Key::Char(more));
        println!("{keys} -> {commit:?}; reopen -> {reopened:?}; +{more} -> {:?}", t.preedit());
        // The same word rebuilt from text instead.
        let mut r = Typing::new(&Settings::default(), &wingosen_typing::lists());
        r.rebuild(&word);
        r.key(Key::Char(more));
        println!("   rebuild {word:?} +{more} -> {:?}", r.preedit());
    }
}
