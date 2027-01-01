use super::*;

#[test]
fn nested_files_are_copied_into_a_folder_that_did_not_exist() {
    let root = tempfile::tempdir().unwrap();
    let from = root.path().join("from");
    std::fs::create_dir_all(from.join("inner")).unwrap();
    std::fs::write(from.join("inner/note.md"), "body").unwrap();
    let to = root.path().join("to/copy");
    copy_tree(&from, &to);
    assert_eq!(
        std::fs::read_to_string(to.join("inner/note.md")).unwrap(),
        "body"
    );
}
