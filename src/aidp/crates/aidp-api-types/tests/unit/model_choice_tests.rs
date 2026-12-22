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

#[test]
fn usage_level_follows_the_thresholds() {
    assert_eq!(UsageLevel::of_used(0.64), UsageLevel::Ok);
    assert_eq!(UsageLevel::of_used(0.65), UsageLevel::Warn);
    assert_eq!(UsageLevel::of_used(0.85), UsageLevel::Critical);
}
