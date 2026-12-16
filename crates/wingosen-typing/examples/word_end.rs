//! What ending a word (Space, punctuation) does in the core, with dropping
//! stray keys off and on, and what a peek of that key says beforehand.

use ngosen_bamboo::typing::{Key, Settings, Typing};

fn main() {
    let lists = wingosen_typing::lists();
    for drop in [false, true] {
        println!("drop_kept_tail={drop}");
        for w in ["issue", "thiss", "dduowjcd", "coongty", "test", "tesst", "google", "vieetj", "office", "status"] {
            for end in [' ', '.', ','] {
                let mut t = Typing::new(&Settings::default(), &lists);
                for c in w.chars() {
                    t.key(Key::Char(c));
                }
                let before = t.preedit().to_owned();
                t.set_drop_kept_tail(drop);
                let peek = t.peek(Key::Char(end));
                let took = t.key(Key::Char(end));
                let commit = t.take_commit();
                let dropped = t.take_dropped_word();
                println!(
                    "  {w:9} {end:?} shown {before:9} took {took} commit {commit:?} preedit {:?} dropped {dropped:?} peek {:?}+{:?}",
                    t.preedit(),
                    peek.commit,
                    peek.preedit
                );
            }
        }
    }
}
