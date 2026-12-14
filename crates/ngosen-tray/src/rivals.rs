//! Other Vietnamese input methods. They read the keyboard themselves, so
//! with Ngo Sen on both add the marks and words come out doubled.
#![cfg_attr(not(windows), allow(dead_code))]

const KNOWN: [(&str, &str); 4] =
    [("unikey", "UniKey"), ("evkey", "EVKey"), ("openkey", "OpenKey"), ("gotiengviet", "GoTiengViet")];

/// The input method an executable name belongs to (UniKeyNT.exe,
/// EVKey64.exe, OpenKey32.exe, GoTiengViet.exe).
pub fn rival(exe: &str) -> Option<&'static str> {
    let exe = exe.to_ascii_lowercase();
    KNOWN.iter().find(|(prefix, _)| exe.starts_with(prefix)).map(|&(_, name)| name)
}

/// The rivals to warn about now: running, and not warned about since they
/// started. `warned` forgets the ones that stopped, so a restart warns again.
pub fn to_warn(running: &[&'static str], warned: &mut Vec<&'static str>) -> Vec<&'static str> {
    warned.retain(|w| running.contains(w));
    let mut new: Vec<_> = running.iter().copied().filter(|r| !warned.contains(r)).collect();
    new.sort_unstable();
    new.dedup();
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(rival("UniKeyNT.exe"), Some("UniKey"));
        assert_eq!(rival("EVKey64.exe"), Some("EVKey"));
        assert_eq!(rival("OpenKey32.exe"), Some("OpenKey"));
        assert_eq!(rival("GoTiengViet.exe"), Some("GoTiengViet"));
        assert_eq!(rival("notepad.exe"), None);
        assert_eq!(rival("key.exe"), None);
    }

    #[test]
    fn warns_once_per_start() {
        let mut warned = Vec::new();
        assert_eq!(to_warn(&["UniKey", "UniKey"], &mut warned), ["UniKey"]);
        warned.push("UniKey");
        assert!(to_warn(&["UniKey"], &mut warned).is_empty());
        // Stopped, then started again.
        assert!(to_warn(&[], &mut warned).is_empty());
        assert_eq!(to_warn(&["UniKey"], &mut warned), ["UniKey"]);
    }
}
