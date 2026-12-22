//! The chat abbreviations the input method expands ("ko" for "không"), and the ones the user keeps as
//! typed. Those are counts in a file every app shares. It is opened the way the input method does:
//! alone, waiting a little for another program, and written in place, never replaced, so packaged apps
//! keep reaching it.

use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::path::Path;

const TABLE: &str = include_str!("../../wingosen-typing/data/chat-shorthand.tsv");
/// The count the input method reads as kept as typed; older versions counted take-backs up to it.
const KEEP_AFTER: u32 = 2;

/// Every abbreviation, those kept as typed first.
pub fn entries(kept: &BTreeSet<String>) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> =
        TABLE.lines().filter_map(|l| l.split_once('\t')).map(|(k, t)| (k.into(), t.into())).collect();
    all.sort_by_cached_key(|e| (!kept.contains(&e.0.to_lowercase()), e.0.clone()));
    all
}

/// Every abbreviation's key, as the table writes it.
pub fn keys() -> Vec<&'static str> {
    TABLE.lines().filter_map(|l| l.split_once('\t')).map(|p| p.0).collect()
}

fn kept_in(text: &str) -> BTreeSet<String> {
    let line = |l: &str| {
        let (key, n) = l.split_once('\t')?;
        (!key.is_empty() && n.trim().parse::<u32>().is_ok_and(|n| n >= KEEP_AFTER)).then(|| key.to_lowercase())
    };
    text.split('\n').filter_map(line).collect()
}

/// The keys kept as typed, in lower case. No file: nothing yet.
pub fn kept(path: &Path) -> Result<BTreeSet<String>> {
    match open_alone(path, OpenOptions::new().read(true)) {
        Ok(mut f) => Ok(kept_in(&read(&mut f)?)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(e) => Err(e),
    }
}

/// Keeps `key` as typed in every app. Its line is appended, even after an older version's count, which
/// the input method ignores: a write cut short cannot lose the other keys.
pub fn keep_as_typed(path: &Path, key: &str) -> Result<()> {
    let mut f = open_alone(path, OpenOptions::new().read(true).write(true).create(true))?;
    let text = read(&mut f)?;
    let gap = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    let line = format!("{gap}{}\t{KEEP_AFTER}\n", key.to_lowercase());
    write_at(&mut f, text.len(), &line, &text)
}

/// Expands `key` again in every app: every line of it goes from the file.
pub fn expand_again(path: &Path, key: &str) -> Result<()> {
    let mut f = match open_alone(path, OpenOptions::new().read(true).write(true)) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        f => f?,
    };
    let text = read(&mut f)?;
    let key = key.to_lowercase();
    let lines = || text.split('\n').filter(|l| !l.is_empty());
    let left: Vec<&str> = lines().filter(|l| l.split('\t').next().unwrap_or("").to_lowercase() != key).collect();
    if left.len() == lines().count() {
        return Ok(());
    }
    // Shorter than before, so written over it and then cut: emptied first, a write that failed would
    // lose the other keys.
    write_at(&mut f, 0, &left.iter().map(|l| format!("{l}\n")).collect::<String>(), &text)
}

fn read(f: &mut File) -> Result<String> {
    let mut text = String::new();
    f.read_to_string(&mut text)?;
    Ok(text)
}

/// Ends the file with `new` from `at` on. When that fails, writes back what it held while no one else
/// can open it.
fn write_at(f: &mut File, at: usize, new: &str, before: &str) -> Result<()> {
    let mut put = |from: usize, what: &str| {
        f.seek(SeekFrom::Start(from as u64))?;
        f.write_all(what.as_bytes())?;
        f.set_len((from + what.len()) as u64)
    };
    let done = put(at, new);
    if done.is_err() {
        let _ = put(0, before);
    }
    done
}

/// Another program holds the file only to change a line.
fn open_alone(path: &Path, how: &mut OpenOptions) -> Result<File> {
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(how, 0);
    const SHARING_VIOLATION: i32 = 32;
    for _ in 0..20 {
        match how.open(path) {
            Err(e) if cfg!(windows) && e.raw_os_error() == Some(SHARING_VIOLATION) => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            done => return done,
        }
    }
    how.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_kept_and_expanded_again() {
        let path = std::env::temp_dir().join(format!("ngosen-chat-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let text = || std::fs::read_to_string(&path).unwrap();
        assert!(kept(&path).unwrap().is_empty());
        expand_again(&path, "ko").unwrap();
        assert!(!path.exists(), "nothing to expand makes no file");

        // An older version's lines: one count short, one kept, and no line break at the end.
        std::fs::write(&path, "dc\t1\nko\t2").unwrap();
        assert_eq!(kept(&path).unwrap(), ["ko".to_string()].into());
        keep_as_typed(&path, "DC").unwrap();
        assert_eq!(text(), "dc\t1\nko\t2\ndc\t2\n");
        let all = entries(&kept(&path).unwrap());
        assert_eq!((all[0].0.as_str(), all[1].0.as_str(), all.len()), ("dc", "ko", TABLE.lines().count()));
        expand_again(&path, "dc").unwrap();
        assert_eq!(text(), "ko\t2\n");
        std::fs::remove_file(&path).unwrap();
    }
}
