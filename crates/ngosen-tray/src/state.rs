//! Which threads have Ngo Sen on, as the DLL reports it, and what follows
//! for the icon and for the Windows 10 fix-up.
#![cfg_attr(not(windows), allow(dead_code))]

use std::collections::HashMap;

pub const LANG_VI: u16 = 0x042A;

/// Past this many threads, the ones that ended are let go.
pub const PRUNE_AT: usize = 256;

#[derive(Default)]
pub struct Threads {
    map: HashMap<u32, Entry>,
    seq: u64,
}

struct Entry {
    pid: u32,
    on: bool,
    seq: u64,
}

impl Threads {
    pub fn set(&mut self, tid: u32, pid: u32, on: bool) {
        self.seq += 1;
        self.map.insert(tid, Entry { pid, on, seq: self.seq });
    }

    /// Ngo Sen's state in the field typed in: its thread's, else the latest
    /// reported in its process (Windows 11 Notepad types on another thread
    /// than its frame's). None when nothing was reported.
    pub fn lookup(&self, tid: u32, pid: u32) -> Option<bool> {
        if let Some(e) = self.map.get(&tid) {
            return Some(e.on);
        }
        if pid == 0 {
            return None;
        }
        self.map.values().filter(|e| e.pid == pid).max_by_key(|e| e.seq).map(|e| e.on)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Keeps the threads `alive` says still run: an id is reused once its
    /// thread ends.
    pub fn retain(&mut self, mut alive: impl FnMut(u32) -> bool) {
        self.map.retain(|&tid, _| alive(tid));
    }
}

/// Whether the icon shows V: what the DLL reported, else whether the
/// keyboard is Vietnamese, which on Windows 11 only Ngo Sen gives.
pub fn shows_on(known: Option<bool>, lang: u16) -> bool {
    known.unwrap_or(lang == LANG_VI)
}

/// Whether Windows 10 typed with its extra "Vietnamese - US keyboard" entry:
/// a Vietnamese keyboard without Ngo Sen on. That entry types plain English
/// letters under a VIE label, so it is moved back to Ngo Sen.
pub fn on_plain_vietnamese(win10: bool, known: Option<bool>, lang: u16) -> bool {
    win10 && lang == LANG_VI && known != Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_then_process_then_none() {
        let mut t = Threads::default();
        t.set(10, 1, true);
        t.set(11, 1, false);
        assert_eq!(t.lookup(10, 1), Some(true));
        // Another thread of process 1: the latest report there.
        assert_eq!(t.lookup(12, 1), Some(false));
        assert_eq!(t.lookup(12, 2), None);
        assert_eq!(t.lookup(12, 0), None);
        t.set(10, 1, true);
        assert_eq!(t.lookup(12, 1), Some(true));
    }

    #[test]
    fn prune() {
        let mut t = Threads::default();
        t.set(1, 1, true);
        t.set(2, 1, true);
        t.retain(|tid| tid == 2);
        assert_eq!(t.len(), 1);
        assert_eq!(t.lookup(1, 0), None);
    }

    #[test]
    fn icon() {
        assert!(shows_on(Some(true), 0x0409));
        assert!(!shows_on(Some(false), LANG_VI));
        assert!(shows_on(None, LANG_VI));
        assert!(!shows_on(None, 0x0409));
    }

    #[test]
    fn fix_up_only_on_windows_10_vietnamese_without_ngo_sen() {
        assert!(on_plain_vietnamese(true, Some(false), LANG_VI));
        assert!(on_plain_vietnamese(true, None, LANG_VI));
        assert!(!on_plain_vietnamese(true, Some(true), LANG_VI));
        // English (Ctrl+Shift) is left alone.
        assert!(!on_plain_vietnamese(true, Some(false), 0x0409));
        assert!(!on_plain_vietnamese(false, Some(false), LANG_VI));
    }
}
