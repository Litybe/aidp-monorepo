use super::*;
use serde_json::json;

fn changes(value: serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
    value.as_object().unwrap().clone()
}

#[test]
fn patch_upserts_keys_and_null_removes_them() {
    let database = StateDb::open_in_memory().unwrap();
    patch(
        &database,
        &changes(json!({"projectOrder": ["b", "a"], "sessionGroupMode": "project"})),
    )
    .unwrap();
    patch(
        &database,
        &changes(json!({"sessionGroupMode": null, "favoriteModels": ["m"]})),
    )
    .unwrap();
    let stored = all(&database).unwrap();
    assert_eq!(stored["projectOrder"], json!(["b", "a"]));
    assert_eq!(stored["favoriteModels"], json!(["m"]));
    assert!(!stored.contains_key("sessionGroupMode"));
}
