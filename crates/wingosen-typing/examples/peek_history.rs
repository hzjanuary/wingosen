//! Does reset() + rebuild() start the peek replay over? Times one peek after
//! many rebuilds, with and without a reset before each.

use std::time::Instant;

use ngosen_bamboo::typing::{Key, Settings, Typing};

fn main() {
    let lists = wingosen_typing::lists();
    for reset_first in [false, true] {
        let mut t = Typing::new(&Settings::default(), &lists);
        for i in 0..2000 {
            if reset_first {
                t.reset();
            }
            t.rebuild(if i % 2 == 0 { "ba" } else { "b" });
        }
        if reset_first {
            t.reset();
        }
        t.rebuild("ba");
        let start = Instant::now();
        let p = t.peek(Key::Char('s'));
        println!("reset_first={reset_first} peek {:?} preedit {:?}", start.elapsed(), p.preedit);
    }
    let mut t = Typing::new(&Settings::default(), &lists);
    t.reset();
    t.rebuild("café");
    print!("rebuild café after reset: preedit {:?}", t.preedit());
    let took = t.key(Key::Char('s'));
    println!(" then s: took {took} commit {:?} preedit {:?}", t.take_commit(), t.preedit());
    let mut t = Typing::new(&Settings::default(), &lists);
    t.rebuild("café");
    println!("rebuild café fresh: preedit {:?}", t.preedit());
}
