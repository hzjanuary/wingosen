//! How many fewer keys the Gõ nhanh settings take than typing in full, in percent of all keys: the
//! table the Linux settings use (settings-gui/core/key_savings.py in ngosen/ngosen), averaged over
//! Vietnamese articles, posts, chats and subtitles. Settings overlap, so totals are looked up.

/// Short typing is for these two, and the savings were measured for them only.
pub fn has_short_typing(method: &str) -> bool {
    matches!(method, "Telex" | "VNI")
}

pub fn percent(w: bool, brackets: bool, finals: bool, onsets: bool) -> u32 {
    // By the key that types ư; brackets type all w does.
    let row = match (brackets, w) {
        (true, _) => [2, 5, 5, 8],
        (_, true) => [1, 3, 4, 6],
        _ => [0, 3, 3, 5],
    };
    row[finals as usize * 2 + onsets as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals_are_those_of_the_linux_settings() {
        assert_eq!([(false, false), (true, false), (false, true)].map(|(f, o)| percent(false, false, f, o)), [0, 3, 3]);
        assert_eq!((percent(true, false, true, false), percent(true, false, true, true)), (4, 6));
        assert_eq!((percent(true, true, false, false), percent(false, true, true, true)), (2, 8));
        let short = ["Telex", "VNI", "Telex + VNI", "VIQR", "Microsoft layout"].map(has_short_typing);
        assert_eq!(short, [true, true, false, false, false]);
    }
}
