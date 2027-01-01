use super::diff_stat_with;

#[test]
fn an_unchanged_tree_is_an_empty_stat_and_not_a_missing_base() {
    let runner = aidp_core::process_runner::ScriptedProcessRunner::new();

    let stat = diff_stat_with(&runner, std::path::Path::new("."), "abc123");

    assert_eq!(stat, Some(Vec::new()));
}
