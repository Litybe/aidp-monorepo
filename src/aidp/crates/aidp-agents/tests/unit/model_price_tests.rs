use super::*;

const USAGE: TokenUsage = TokenUsage {
    input: 1_000_000,
    output: 500_000,
    cache_creation: 0,
    cache_read: 2_000_000,
};

fn entry() -> ProviderEntry {
    serde_json::from_str(
        r#"{"models":{"low":"m","medium":"unpriced"},
                "prices":{"m":{"input":1.0,"output":2.0,"cache_read":0.5}}}"#,
    )
    .unwrap()
}

#[test]
fn a_provider_prefix_and_an_effort_suffix_are_not_part_of_the_price_key() {
    for model in ["vendor/m", "m-high", "vendor/m-low"] {
        assert_eq!(priced_by_entry(&entry(), Some(model), &USAGE), Some(3.0));
    }
}

#[test]
fn prices_tokens_per_million_and_skips_a_missing_cache_rate() {
    assert_eq!(priced_by_entry(&entry(), Some("m"), &USAGE), Some(3.0));
}

#[test]
fn a_tier_resolves_through_the_entry_models() {
    assert_eq!(priced_by_entry(&entry(), Some("low"), &USAGE), Some(3.0));
    assert_eq!(priced_by_entry(&entry(), Some("haiku"), &USAGE), Some(3.0));
}

#[test]
fn an_unlisted_model_or_a_tier_mapped_to_an_unpriced_model_is_not_priced() {
    assert_eq!(priced_by_entry(&entry(), Some("other"), &USAGE), None);
    assert_eq!(priced_by_entry(&entry(), Some("medium"), &USAGE), None);
    assert_eq!(priced_by_entry(&entry(), None, &USAGE), None);
}
