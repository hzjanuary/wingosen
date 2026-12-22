//! Other Vietnamese input methods. They read the keyboard themselves and
//! rewrite words over Ngo Sen: letters go missing, double or get the wrong mark.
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

/// Why the user is warned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The program runs beside Ngo Sen.
    Running,
    /// A word just typed was rewritten.
    Overwrote,
}

/// The title and text of the warning. It asks to quit the other program, not
/// to switch it to English: OpenKey keeps that choice per app by default, so
/// it would go on in the others.
pub fn warning(names: &[&str], why: Why) -> (String, String) {
    let name = match names {
        [name] => name,
        // Several names do not fit in a notification title.
        _ if why == Why::Running => "Có bộ gõ khác",
        _ => "Bộ gõ khác",
    };
    let (title, what) = match why {
        Why::Running => (format!("{name} đang chạy nền, ghi đè phím của Ngó Sen"), "Chữ gõ ra"),
        Why::Overwrote => (format!("{name} vừa ghi đè phím của Ngó Sen"), "Chữ vừa gõ"),
    };
    let text = format!(
        "{what} có thể bị mất, bị lặp hoặc sai dấu. Hãy thoát {}, chỉ dùng một bộ gõ. Bấm để xem cách tắt.",
        names.join(", ")
    );
    (title, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warning_fits_the_notification() {
        let all: Vec<_> = KNOWN.iter().map(|&(_, name)| name).collect();
        for why in [Why::Running, Why::Overwrote] {
            for names in all.iter().map(std::slice::from_ref).chain([&all[..]]) {
                let (title, text) = warning(names, why);
                // NOTIFYICONDATAW's fields, less the final zero.
                assert!(title.encode_utf16().count() < 64, "{title}");
                assert!(text.encode_utf16().count() < 256, "{text}");
                assert!(names.iter().all(|n| text.contains(n)), "{text}");
            }
        }
        assert_eq!(warning(&["OpenKey"], Why::Running).0, "OpenKey đang chạy nền, ghi đè phím của Ngó Sen");
        assert_eq!(warning(&["OpenKey"], Why::Overwrote).0, "OpenKey vừa ghi đè phím của Ngó Sen");
    }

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
