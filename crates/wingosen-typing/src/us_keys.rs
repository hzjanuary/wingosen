//! What a key types on the US keyboard, for when Windows still types with its
//! own Vietnamese layout: that one has ă â ê ô, five tones and đ on the number
//! row, and ư ơ ₫ on other keys.

/// The character the US layout types for a virtual key other than a letter.
/// None for keys that type the same on both (space, most of the keypad) and
/// for keys that type nothing. Caps Lock changes none of them.
pub fn us_char(vk: usize, shift: bool) -> Option<char> {
    let (plain, shifted) = match vk {
        0x30..=0x39 => {
            let n = vk - 0x30;
            (b"0123456789"[n], b")!@#$%^&*("[n])
        }
        // The keypad's decimal key.
        0x6E => (b'.', b'.'),
        0xBA => (b';', b':'),
        0xBB => (b'=', b'+'),
        0xBC => (b',', b'<'),
        0xBD => (b'-', b'_'),
        0xBE => (b'.', b'>'),
        0xBF => (b'/', b'?'),
        0xC0 => (b'`', b'~'),
        0xDB => (b'[', b'{'),
        0xDC | 0xE2 => (b'\\', b'|'),
        0xDD => (b']', b'}'),
        0xDE => (b'\'', b'"'),
        _ => return None,
    };
    Some(if shift { shifted } else { plain } as char)
}

/// Whether a layout under the Vietnamese language is Windows' own one, by
/// what its `1` key types. The layout's name does not tell: Windows can hand
/// out the US substitute's handle and still type with its own.
pub fn is_stock_vietnamese(language: u16, one_key: Option<char>) -> bool {
    language == 0x042A && one_key == Some('ă')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_row_types_digits_and_symbols() {
        let row: String = (0x30..=0x39).filter_map(|vk| us_char(vk, false)).collect();
        let shifted: String = (0x30..=0x39).filter_map(|vk| us_char(vk, true)).collect();
        assert_eq!(row, "0123456789");
        assert_eq!(shifted, ")!@#$%^&*(");
    }

    #[test]
    fn punctuation_types_as_on_a_us_keyboard() {
        let keys = [0xBA, 0xBB, 0xBC, 0xBD, 0xBE, 0xBF, 0xC0, 0xDB, 0xDC, 0xDD, 0xDE];
        let plain: String = keys.iter().filter_map(|&vk| us_char(vk, false)).collect();
        let shifted: String = keys.iter().filter_map(|&vk| us_char(vk, true)).collect();
        assert_eq!(plain, ";=,-./`[\\]'");
        assert_eq!(shifted, ":+<_>?~{|}\"");
    }

    #[test]
    fn letters_space_and_control_keys_are_left_alone() {
        for vk in [0x08, 0x09, 0x0D, 0x20, 0x41, 0x5A, 0x61, 0x70, 0xE7] {
            assert_eq!(us_char(vk, false), None, "{vk:#x}");
        }
    }

    #[test]
    fn only_the_stock_vietnamese_layout_is_replaced() {
        assert!(is_stock_vietnamese(0x042A, Some('ă')));
        // The US substitute, or a layout the user chose for Vietnamese.
        assert!(!is_stock_vietnamese(0x042A, Some('1')));
        assert!(!is_stock_vietnamese(0x042A, Some('&')));
        assert!(!is_stock_vietnamese(0x042A, None));
        assert!(!is_stock_vietnamese(0x0409, Some('ă')));
    }
}
