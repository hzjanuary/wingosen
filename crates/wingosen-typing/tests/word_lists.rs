//! The copies in data/ that no code of this crate reads.

mod core_data;

/// The settings window takes these words out of backup files of the Linux
/// editions: it must be the spelling dictionary of the pinned core.
#[test]
fn the_copied_dictionary_is_the_cores() {
    let core = std::fs::read_to_string(core_data::path("dictionaries/vietnamese.cm.dict")).unwrap();
    assert!(core.lines().count() > 8000);
    assert_eq!(include_str!("../data/vietnamese.cm.dict"), core, "run tools/word-lists.sh");
}
