use crate::models::enums::source::Source;

#[test]
fn parse_list_ignores_the_retired_run_source() {
    assert_eq!(Source::parse_list("bible,run").unwrap(), [Source::Bible]);
    assert!(Source::parse_list("run").unwrap().is_empty());
    assert!(Source::parse_list("bible,nope").is_err());
}
