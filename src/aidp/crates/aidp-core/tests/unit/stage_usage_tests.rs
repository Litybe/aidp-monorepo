use super::*;
use crate::tokens::TokenUsage;

#[test]
fn the_four_counters_add_up_and_nothing_else_moves() {
    let mut total = StageUsage {
        input: 1,
        output: 2,
        ..StageUsage::default()
    };
    total.add(&StageUsage {
        input: 10,
        output: 20,
        cache_creation: 30,
        cache_read: 40,
        model: Some("opus".to_string()),
        cost_usd: Some(1.0),
        ..StageUsage::default()
    });
    assert_eq!(total.billable(), 103);
    assert_eq!(total.model, None);
    assert_eq!(total.cost_usd, None);
}

#[test]
fn a_transcript_adds_to_each_counter_and_all_four_are_billable() {
    let mut usage = StageUsage {
        input: 1,
        ..Default::default()
    };
    usage.add_transcript(&TokenUsage {
        input_tokens: 10,
        output_tokens: 20,
        cache_creation_input_tokens: 30,
        cache_read_input_tokens: 40,
        ..Default::default()
    });
    assert_eq!(
        (
            usage.input,
            usage.output,
            usage.cache_creation,
            usage.cache_read
        ),
        (11, 20, 30, 40)
    );
    assert_eq!(usage.billable(), 101);
}
