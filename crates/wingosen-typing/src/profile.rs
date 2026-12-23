//! The Windows languages Ngó Sen's keyboard is registered under.

/// Vietnamese: where the keyboard is listed unless the user picks the other style. The taskbar
/// shows VIE and ENG, and Windows switches between the two languages.
pub const VIETNAMESE_PROFILE_LANGUAGE: u16 = 0x042A;

/// English of the United States, the United Kingdom and Australia, for the style of UniKey and
/// EVKey: the keyboard sits beside the English one the user has, the taskbar keeps showing English
/// and Ngó Sen's own icon tells the two apart. The first is the one added for a user with none.
pub const ENGLISH_PROFILE_LANGUAGES: [u16; 3] = [0x0409, 0x0809, 0x0C09];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_english_language_is_english_and_listed_once() {
        let mut seen = std::collections::BTreeSet::new();
        for id in ENGLISH_PROFILE_LANGUAGES {
            // The low ten bits name the language; 9 is English.
            assert_eq!(id & 0x3FF, 9, "{id:#06x}");
            assert!(seen.insert(id), "{id:#06x} twice");
        }
        assert_eq!(ENGLISH_PROFILE_LANGUAGES[0], 0x0409);
        assert!(!ENGLISH_PROFILE_LANGUAGES.contains(&VIETNAMESE_PROFILE_LANGUAGE));
    }
}
