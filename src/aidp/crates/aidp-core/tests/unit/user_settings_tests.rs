use super::*;

#[test]
fn the_backup_keeps_the_original_across_two_writes() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.json");
    std::fs::write(&file, "original").unwrap();
    replace(&file, "first").unwrap();
    replace(&file, "second").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "second");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("settings.json.bak")).unwrap(),
        "original"
    );
}

#[test]
fn a_failed_backup_leaves_the_file_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.json");
    std::fs::write(&file, "original").unwrap();
    std::fs::create_dir(dir.path().join("settings.json.bak")).unwrap();
    assert!(replace(&file, "next").is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "original");
}

#[test]
fn a_byte_order_mark_is_not_part_of_the_text() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.json");
    std::fs::write(&file, "\u{feff}{}").unwrap();
    assert_eq!(read_text(&file).unwrap(), "{}");
}
