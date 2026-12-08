//! Time and memory to build the core's word lists, which every process that
//! types builds once. Linux only (reads /proc for memory).

use std::time::Instant;

use ngosen_bamboo::typing::{Key, Lists, Settings, Typing};

const ENGLISH: &str = include_str!("../data/english-common.txt");
const KEEP: &str = include_str!("../data/keep-words.txt");

fn rss_kib() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.trim().trim_end_matches(" kB").trim().parse().ok())
        .unwrap_or(0)
}

fn main() {
    let before = rss_kib();
    let t = Instant::now();
    let lists = Lists::new(ENGLISH, KEEP);
    let built = t.elapsed();
    let after = rss_kib();
    let t = Instant::now();
    let mut typing = Typing::new(&Settings::default(), &lists);
    for c in "vieetj".chars() {
        typing.key(Key::Char(c));
    }
    let first_word = t.elapsed();
    println!(
        "lists built in {:.1} ms, RSS +{} KiB ({} -> {}); first engine + word {:.2} ms, preedit {} chars",
        built.as_secs_f64() * 1000.0,
        after.saturating_sub(before),
        before,
        after,
        first_word.as_secs_f64() * 1000.0,
        typing.preedit().chars().count()
    );
    let t = Instant::now();
    let empty = Lists::new("", "");
    println!("empty lists (built-in Vietnamese only) in {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
    drop(empty);
}
