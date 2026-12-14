//! The input methods the menu offers, as the DLL's menu does. Listed here
//! rather than taken from wingosen-typing, which would bring the typing
//! engine and its word lists into a program that never types.
#![cfg_attr(not(windows), allow(dead_code))]

pub const OFFERED: [&str; 6] = ["Telex", "VNI", "Telex + VNI", "Telex + VNI + VIQR", "VIQR", "Microsoft layout"];

/// The offered method a stored `InputMethod` names, in any case; Telex for
/// none, as the DLL types.
pub fn current(stored: Option<&str>) -> &'static str {
    stored.and_then(|s| OFFERED.iter().copied().find(|m| m.eq_ignore_ascii_case(s))).unwrap_or("Telex")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_list_as_the_dll() {
        let dll: Vec<_> = wingosen_typing::offered_input_methods().collect();
        assert_eq!(dll, OFFERED);
    }

    #[test]
    fn stored_name_in_any_case() {
        assert_eq!(current(Some("vni")), "VNI");
        assert_eq!(current(Some("telex + vni + viqr")), "Telex + VNI + VIQR");
        assert_eq!(current(Some("nothing")), "Telex");
        assert_eq!(current(None), "Telex");
    }
}
