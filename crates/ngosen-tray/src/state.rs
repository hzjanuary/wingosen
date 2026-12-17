//! Which threads have Ngo Sen on, as the DLL reports it, and what follows
//! for the icon and for the Windows 10 fix-up.
#![cfg_attr(not(windows), allow(dead_code))]

use std::collections::HashMap;

pub const LANG_VI: u16 = 0x042A;
/// The keyboard layout Ngo Sen runs over, and Windows 10's extra entry has:
/// US keys (0409) under Vietnamese (042A). Another Vietnamese keyboard the
/// user picked (042A042A) is left alone.
pub const HKL_PLAIN: u32 = 0x0409_042A;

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

    /// Ngo Sen's state in the app typed in: the latest report from any of its
    /// threads. Windows switches the keyboard for the whole app, but Windows 11
    /// Notepad runs Ngo Sen on several threads and the one that reports a
    /// switch is not the focused one, whose own last report is stale (seen on
    /// the VM). The thread's own report only when the process is unknown.
    pub fn lookup(&self, tid: u32, pid: u32) -> Option<bool> {
        if pid == 0 {
            return self.map.get(&tid).map(|e| e.on);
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
/// keyboard is the layout Ngo Sen runs over (Windows' own Vietnamese
/// keyboard, 042A042A, is not Ngo Sen). Never on a keyboard of another
/// language: the DLL does not always report off when the tray or Win+Space
/// switches away, and its last "on" would keep the icon at V in English.
pub fn shows_on(known: Option<bool>, hkl: u32) -> bool {
    (hkl & 0xFFFF) as u16 == LANG_VI && known.unwrap_or(hkl == HKL_PLAIN)
}

/// Whether Windows 10 typed with its extra "Vietnamese - US keyboard" entry:
/// a Vietnamese keyboard without Ngo Sen on. That entry types plain English
/// letters under a VIE label, so it is moved back to Ngo Sen.
pub fn on_plain_vietnamese(win10: bool, known: Option<bool>, hkl: u32) -> bool {
    win10 && hkl == HKL_PLAIN && known != Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_in_process_then_thread_then_none() {
        let mut t = Threads::default();
        t.set(10, 1, true);
        t.set(11, 1, false);
        // Thread 10's own report is older than thread 11's switch.
        assert_eq!(t.lookup(10, 1), Some(false));
        assert_eq!(t.lookup(12, 1), Some(false));
        assert_eq!(t.lookup(12, 2), None);
        assert_eq!(t.lookup(10, 0), Some(true));
        assert_eq!(t.lookup(12, 0), None);
        t.set(10, 1, true);
        assert_eq!(t.lookup(11, 1), Some(true));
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
        assert!(shows_on(Some(true), HKL_PLAIN));
        // A report left from before a switch to English: English shows E.
        assert!(!shows_on(Some(true), 0x0409_0409));
        assert!(!shows_on(Some(false), HKL_PLAIN));
        assert!(shows_on(None, HKL_PLAIN));
        assert!(!shows_on(None, 0x0409_0409));
        assert!(!shows_on(None, 0x042A_042A));
    }

    #[test]
    fn fix_up_only_on_windows_10_vietnamese_without_ngo_sen() {
        assert!(on_plain_vietnamese(true, Some(false), HKL_PLAIN));
        assert!(on_plain_vietnamese(true, None, HKL_PLAIN));
        assert!(!on_plain_vietnamese(true, Some(true), HKL_PLAIN));
        // English (Ctrl+Shift) is left alone.
        assert!(!on_plain_vietnamese(true, Some(false), 0x0409_0409));
        // So is Windows' own Vietnamese keyboard, picked on purpose.
        assert!(!on_plain_vietnamese(true, Some(false), 0x042A_042A));
        assert!(!on_plain_vietnamese(false, Some(false), HKL_PLAIN));
    }
}
