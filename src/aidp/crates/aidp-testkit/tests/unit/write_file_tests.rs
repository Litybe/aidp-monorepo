use super::*;

#[test]
fn missing_parents_are_created_and_the_content_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_file(dir.path(), "a/b/c.txt", "first");
    assert_eq!(path, dir.path().join("a/b/c.txt"));
    write_file(dir.path(), "a/b/c.txt", [0u8, 255]);
    assert_eq!(std::fs::read(path).unwrap(), [0u8, 255]);
}

#[test]
fn an_absolute_path_ignores_the_root() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("empty");
    assert_eq!(write_file(Path::new("unused"), &target, ""), target);
    assert_eq!(std::fs::read(target).unwrap(), b"");
}
