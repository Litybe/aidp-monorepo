use super::*;

#[test]
fn sub_rows_are_named_after_their_stage() {
    assert_eq!(row_name("implement", "T1"), "implement#T1");
}

#[test]
fn a_stage_owns_its_row_and_its_sub_rows_only() {
    assert!(is_row_of("implement", "implement"));
    assert!(is_row_of("implement#T1", "implement"));
    assert!(!is_row_of("implement_more#T1", "implement"));
    assert!(!is_row_of("plan", "implement"));
    assert_eq!(split_row("implement#T1"), Some(("implement", "T1")));
    assert_eq!(split_row("implement"), None);
}
