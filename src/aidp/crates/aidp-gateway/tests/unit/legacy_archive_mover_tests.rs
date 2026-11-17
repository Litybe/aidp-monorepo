use super::*;
use aidp_testkit::TempWorkspace;

#[test]
fn a_file_moves_and_never_overwrites() {
    let root = TempWorkspace::new("archive-move-file");
    let source = root.child("a/file.txt");
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    fs::write(&source, "one").unwrap();
    let destination = root.child("out/deep/file.txt");
    move_path(&source, &destination).unwrap();
    assert!(!source.exists());
    assert_eq!(fs::read_to_string(&destination).unwrap(), "one");
    fs::write(&source, "two").unwrap();
    assert!(move_path(&source, &destination).is_err());
    assert_eq!(fs::read_to_string(&source).unwrap(), "two");
    assert_eq!(fs::read_to_string(&destination).unwrap(), "one");
}

#[test]
fn the_copy_fallback_moves_a_whole_folder_and_removes_the_source() {
    let root = TempWorkspace::new("archive-copy-folder");
    let source = root.child("TODO");
    fs::create_dir_all(source.join(".state")).unwrap();
    fs::write(source.join("a.md"), "a").unwrap();
    fs::write(source.join(".state/events.jsonl"), "{}\n").unwrap();
    let destination = root.child("archive/TODO");
    copy_then_remove(&source, &destination).unwrap();
    assert!(!source.exists());
    assert_eq!(fs::read_to_string(destination.join("a.md")).unwrap(), "a");
    assert_eq!(
        fs::read_to_string(destination.join(".state/events.jsonl")).unwrap(),
        "{}\n"
    );
}

#[test]
fn content_comparison_catches_a_difference_of_equal_length() {
    let root = TempWorkspace::new("archive-compare");
    fs::write(root.child("left"), "abc").unwrap();
    fs::write(root.child("right"), "abd").unwrap();
    assert!(!same_content(&root.child("left"), &root.child("right")).unwrap());
    fs::write(root.child("right"), "abc").unwrap();
    assert!(same_content(&root.child("left"), &root.child("right")).unwrap());
}
