//! The input methods the menu offers: the typing core's list, so the tray
//! and the DLL cannot drift apart. Only the list is used; the linker drops
//! the typing engine and its word lists (exe size checked when this was
//! added).
#![cfg_attr(not(windows), allow(dead_code))]

pub fn offered(current: &str) -> impl Iterator<Item = &'static str> {
    wingosen_typing::offered_input_methods(current)
}

/// The method a stored `InputMethod` names, in any case; Telex for
/// none, as the DLL types.
pub fn current(stored: Option<&str>) -> &'static str {
    stored.and_then(wingosen_typing::input_method).unwrap_or("Telex")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_name_in_any_case() {
        assert_eq!(current(Some("vni")), "VNI");
        assert_eq!(current(Some("telex + vni + viqr")), "Telex + VNI + VIQR");
        assert_eq!(current(Some("nothing")), "Telex");
        assert_eq!(current(None), "Telex");
    }
}
