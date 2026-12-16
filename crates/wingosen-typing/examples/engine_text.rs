//! Prints what the core engine shows for each line of keys on stdin, before
//! Space, the way the host leaves Space to the app. First argument: input method.

use std::io::BufRead;

use ngosen_bamboo::typing::{Key, Settings, Typing};

fn main() {
    let method = std::env::args().nth(1).unwrap_or_else(|| "Telex".into());
    let settings = Settings { input_method: method, ..Settings::default() };
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut out = String::new();
        for word in line.split(' ') {
            let mut t = Typing::new(&settings, &wingosen_typing::lists());
            for ch in word.chars() {
                if !t.key(Key::Char(ch)) {
                    out.push_str(&t.take_commit());
                    out.push_str(t.preedit());
                    t.reset();
                    out.push(ch);
                    continue;
                }
                out.push_str(&t.take_commit());
            }
            out.push_str(t.preedit());
            out.push(' ');
        }
        out.pop();
        println!("{line}\t{out}");
    }
}
