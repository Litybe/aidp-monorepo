use super::*;
use serde_json::json;

#[test]
fn the_text_spellings_of_false_and_empty_values_are_false() {
    for falsy in [
        json!(null),
        json!(false),
        json!(0),
        json!(0.0),
        json!(""),
        json!("false"),
        json!("0"),
        json!([]),
        json!({}),
    ] {
        assert!(!is_truthy(&falsy), "{falsy}");
    }
    for truthy in [
        json!(true),
        json!(-1),
        json!("x"),
        json!("False"),
        json!([0]),
        json!({"a": 1}),
    ] {
        assert!(is_truthy(&truthy), "{truthy}");
    }
}
