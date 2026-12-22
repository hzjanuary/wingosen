//! What the installed input method's file name says of it.

/// "1.0.0" and the build stamp (UTC yyyyMMddHHmm). A reinstall over a DLL still loaded names the new
/// one "-2", "-3"…
pub fn dll_version(path: &str) -> Option<(&str, &str)> {
    let name = path.rsplit(['\\', '/']).next()?;
    let mut parts = name.strip_prefix("ngosen-tsf-")?.strip_suffix(".dll")?.split('-');
    let (version, stamp) = (parts.next()?, parts.next()?);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let known = version.split('.').all(digits) && stamp.len() == 12 && digits(stamp) && parts.next().is_none_or(digits);
    (known && parts.next().is_none()).then_some((version, stamp))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_in_the_name() {
        let folder = r"C:\Program Files\NgoSen\";
        assert_eq!(dll_version(&format!("{folder}ngosen-tsf-1.4.0-202612220435.dll")), Some(("1.4.0", "202612220435")));
        assert_eq!(
            dll_version(&format!("{folder}ngosen-tsf-1.4.0-202612220435-2.dll")),
            Some(("1.4.0", "202612220435"))
        );
        for other in
            ["ngosen-tsf-1.4.0.dll", "ngosen-tsf-x-202612220435.dll", "ngosen-tsf-1.4.0-2026.dll", "else.dll", ""]
        {
            assert_eq!(dll_version(other), None, "{other}");
        }
    }
}
