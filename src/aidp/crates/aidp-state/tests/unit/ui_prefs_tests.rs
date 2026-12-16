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

#[test]
fn every_studio_pref_key_is_accepted() {
    let database = StateDb::open_in_memory().unwrap();
    let keys = [
        "projectAppearance",
        "sessionPanelWidth",
        "sidebarWidth",
        "foldedSections",
        "sessionGroupMode",
        "projectOrder",
        "favoriteModels",
    ];
    let all_keys: serde_json::Map<String, serde_json::Value> =
        keys.iter().map(|key| (key.to_string(), json!(1))).collect();
    patch(&database, &all_keys).unwrap();
    let stored = all(&database).unwrap();
    for key in keys {
        assert!(stored.contains_key(key), "{key} dropped");
    }
}
