//! The user's own words (DictionaryWords): what may be added, by the input method's own rules, and
//! finding a word in a list as a person types it.

use crate::words::count;
use wingosen_typing::{MAX_DICTIONARY_WORD_CHARS, MAX_DICTIONARY_WORDS, composed_lowercase, dictionary_word};

pub const NAME: &str = "DictionaryWords";

/// The word in the box, made ready to store; else why not, with nothing to say for an empty box.
pub fn candidate(typed: &str, saved: &[String]) -> Result<String, String> {
    if typed.trim().is_empty() {
        return Err(String::new());
    }
    let Some(word) = dictionary_word(typed) else {
        return Err(format!(
            "Chỉ một chữ tiếng Việt, tối đa {MAX_DICTIONARY_WORD_CHARS} chữ cái: không dấu cách, số hay dấu câu."
        ));
    };
    if saved.contains(&word) {
        return Err(format!("“{word}” đã có trong danh sách."));
    }
    if saved.len() >= MAX_DICTIONARY_WORDS {
        return Err(format!("Danh sách đã đủ {} chữ: hãy xoá bớt trước.", count(MAX_DICTIONARY_WORDS)));
    }
    Ok(word)
}

/// The list with the word in its place.
pub fn with(saved: &[String], word: &str) -> Vec<String> {
    let mut all = saved.to_vec();
    all.push(word.into());
    all.sort();
    all
}

/// The same text for every way of writing it: capitals, marks typed apart from their letter, either
/// tone placement (learned words are stored with the newer one).
pub fn fold(text: &str) -> String {
    const PLACES: [(&str, &str); 15] = [
        ("òa", "oà"),
        ("óa", "oá"),
        ("ỏa", "oả"),
        ("õa", "oã"),
        ("ọa", "oạ"),
        ("òe", "oè"),
        ("óe", "oé"),
        ("ỏe", "oẻ"),
        ("õe", "oẽ"),
        ("ọe", "oẹ"),
        ("ùy", "uỳ"),
        ("úy", "uý"),
        ("ủy", "uỷ"),
        ("ũy", "uỹ"),
        ("ụy", "uỵ"),
    ];
    PLACES.iter().fold(composed_lowercase(text.trim()), |t, (older, newer)| t.replace(older, newer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_added_once_and_composed() {
        let saved = vec!["khum".to_string(), "zalo".into()];
        assert_eq!(candidate(" Roe\u{301} ", &saved).unwrap(), "roé");
        assert_eq!(candidate("  ", &saved), Err(String::new()));
        assert!(candidate("KHUM", &saved).unwrap_err().contains("đã có"));
        for bad in ["hai chữ", "a1", "a.b", "nghiengnghi"] {
            assert!(candidate(bad, &saved).unwrap_err().starts_with("Chỉ một chữ"), "{bad}");
        }
        assert_eq!(with(&saved, "tbong"), ["khum", "tbong", "zalo"]);
        let full = vec!["a".to_string(); MAX_DICTIONARY_WORDS];
        assert!(candidate("b", &full).unwrap_err().contains("10.000"));
    }

    #[test]
    fn a_search_finds_every_way_of_writing() {
        for typed in ["roé", "róe", "ROÉ", "ro", "roe\u{301}", " oé"] {
            assert!(fold("roé").contains(&fold(typed)), "{typed}");
        }
        assert_eq!((fold("Tủy").as_str(), fold("hoàn").as_str()), ("tuỷ", "hoàn"));
        assert!(!fold("roé").contains(&fold("roe")), "marks still count");
    }
}
