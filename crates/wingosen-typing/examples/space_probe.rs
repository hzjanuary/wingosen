//! What Space does to a word in the core engine, for the word-end work.

use ngosen_bamboo::typing::{Key, Lists, Settings, Typing};

fn main() {
    let lists = Lists::new(include_str!("../data/english-common.txt"), include_str!("../data/keep-words.txt"));
    for w in ["issue", "thiss", "dduowjcd", "coongty", "test", "tesst", "google"] {
        let mut t = Typing::new(&Settings::default(), &lists);
        for c in w.chars() {
            t.key(Key::Char(c));
        }
        let before = t.preedit().to_owned();
        t.set_drop_kept_tail(true);
        let took = t.key(Key::Char(' '));
        let commit = t.take_commit();
        let dropped = t.take_dropped_word();
        println!(
            "{w:10} before space {before:10} space took {took} commit {commit:?} preedit {:?} dropped {dropped:?}",
            t.preedit()
        );
    }
}
