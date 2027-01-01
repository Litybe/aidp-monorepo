use super::*;

#[test]
fn the_first_number_whose_path_is_free_is_taken() {
    let folder = tempfile::tempdir().unwrap();
    let named = |number: i64| folder.path().join(format!("note-{number}.md"));
    assert_eq!(first_free(named), named(1));
    std::fs::write(named(1), "").unwrap();
    std::fs::write(named(2), "").unwrap();
    assert_eq!(first_free(named), named(3));
}
