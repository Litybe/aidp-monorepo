use super::*;
use serde_json::json;

#[test]
fn objects_merge_key_by_key_and_any_other_value_replaces() {
    let mut target = json!({"a": {"keep": 1, "swap": [1, 2]}, "b": {"c": 2}, "d": 3});

    merge_json(
        &mut target,
        &json!({"a": {"swap": [3], "new": null}, "b": 4, "d": {"e": 5}}),
    );

    assert_eq!(
        target,
        json!({"a": {"keep": 1, "swap": [3], "new": null}, "b": 4, "d": {"e": 5}})
    );
}
