use aidp_api_types::{ModelChoice, UsageLevel};

#[test]
fn model_choice_accepts_only_its_efforts() {
    let choice = ModelChoice::new("opus", &["low", "high"]);
    assert!(choice.accepts("high"));
    assert!(!choice.accepts("max"));
}

#[test]
fn usage_level_serializes_lowercase() {
    assert_eq!(
        serde_json::to_string(&UsageLevel::Critical).unwrap(),
        "\"critical\""
    );
}
