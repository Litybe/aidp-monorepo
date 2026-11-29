use super::*;

#[test]
fn context_measures_the_tokens_against_the_window() {
    let usage = context_usage(160_010, Some("claude-opus-4"), None);
    assert_eq!(usage.tokens, 160_010);
    assert_eq!(usage.window, DEFAULT_CONTEXT_WINDOW);
    assert_eq!(usage.percent, 80.0);
}

#[test]
fn extended_model_name_selects_the_big_window() {
    let usage = context_usage(500_000, Some("claude-opus-4[1m]"), None);
    assert_eq!(usage.window, EXTENDED_CONTEXT_WINDOW);
    assert_eq!(usage.percent, 50.0);
}

#[test]
fn compaction_is_counted_and_survives_the_next_message() {
    let mut context = None;
    record_compaction(&mut context, 42);
    let next = context_usage(5, Some("m"), context.as_ref());
    assert_eq!(next.compactions, 1);
    assert_eq!(next.last_compacted_at, Some(42));
}
