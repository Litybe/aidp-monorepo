use super::*;

#[test]
fn db_path_is_state_db_under_the_state_dir() {
    let dir = Path::new("some").join("dir");
    assert_eq!(db_path(&dir), dir.join("state.db"));
}
