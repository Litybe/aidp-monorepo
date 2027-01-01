use super::*;

#[test]
fn order_duplicates_and_empty_strings_are_kept() {
    assert_eq!(strings(&["b", "", "b"]), vec!["b", "", "b"]);
    assert!(strings(&[]).is_empty());
}
