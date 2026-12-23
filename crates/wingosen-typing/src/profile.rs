//! The Windows languages Ngó Sen's keyboard is registered under.

/// English, as its common regional variants: United States, United Kingdom, Australia, Canada, New
/// Zealand, Ireland, South Africa, Philippines, Hong Kong, India, Malaysia, Singapore. The keyboard
/// sits beside the English one the user already has, so the taskbar keeps showing English and
/// Windows adds no Vietnamese keyboard of its own. The first is the one added for a user with no
/// English language.
pub const PROFILE_LANGUAGES: [u16; 12] =
    [0x0409, 0x0809, 0x0C09, 0x1009, 0x1409, 0x1809, 0x1C09, 0x3409, 0x3C09, 0x4009, 0x4409, 0x4809];

/// Vietnamese, where versions up to 1.5 registered.
pub const FORMER_PROFILE_LANGUAGE: u16 = 0x042A;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_is_english_and_listed_once() {
        let mut seen = std::collections::BTreeSet::new();
        for id in PROFILE_LANGUAGES {
            // The low ten bits name the language; 9 is English.
            assert_eq!(id & 0x3FF, 9, "{id:#06x}");
            assert!(seen.insert(id), "{id:#06x} twice");
        }
        assert_eq!(PROFILE_LANGUAGES[0], 0x0409);
        assert!(!PROFILE_LANGUAGES.contains(&FORMER_PROFILE_LANGUAGE));
    }
}
