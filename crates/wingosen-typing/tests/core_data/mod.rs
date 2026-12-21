//! Data files of the pinned core, from its checkout in Cargo's git cache.

use std::path::PathBuf;

/// `name` in the core's data folder.
pub fn path(name: &str) -> PathBuf {
    // As Cargo finds its home: CARGO_HOME, else `.cargo` in the
    // user's home (USERPROFILE on Windows).
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|h| PathBuf::from(h).join(".cargo"))
        })
        .expect("CARGO_HOME, HOME or USERPROFILE");
    let checkouts = home.join("git").join("checkouts");
    std::fs::read_dir(&checkouts)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|d| d.file_name().to_string_lossy().starts_with("ngosen-"))
        .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
        .filter(|d| d.file_name().to_string_lossy().starts_with(&core_rev()[..7]))
        .map(|d| d.path().join("data").join(name))
        .find(|p| p.exists())
        .unwrap_or_else(|| panic!("{name} of core {} not under {}", core_rev(), checkouts.display()))
}

/// The core commit Cargo.toml pins, read from it so a bump cannot leave
/// the tests on an older checkout.
fn core_rev() -> &'static str {
    let manifest = include_str!("../../Cargo.toml");
    let line = manifest.lines().find(|l| l.starts_with("ngosen-bamboo")).expect("ngosen-bamboo in Cargo.toml");
    let rev = line.split("rev = \"").nth(1).and_then(|r| r.split('"').next()).expect("a rev for ngosen-bamboo");
    assert!(rev.len() >= 7, "rev too short: {rev}");
    rev
}
