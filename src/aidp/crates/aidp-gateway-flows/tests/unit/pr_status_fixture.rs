//! A `PrStatus` for tests: an empty status with the fields of `patch` laid over it.

use aidp_integrations::pr::{build_status, BranchRules, PrStatus};
use serde_json::{json, Value};

fn overlay(document: &mut Value, patch: Value) {
    match (document, patch) {
        (Value::Object(document), Value::Object(patch)) => {
            for (key, value) in patch {
                overlay(document.entry(key).or_insert(Value::Null), value);
            }
        }
        (document, patch) => *document = patch,
    }
}

pub(crate) fn pr_status(patch: Value) -> PrStatus {
    let data = json!({ "repository": { "pullRequest": { "number": 1 } } });
    let base = build_status("o/r", &data, None, BranchRules::default(), String::new()).unwrap();
    let mut document = serde_json::to_value(base).unwrap();
    overlay(&mut document, patch);
    serde_json::from_value(document).unwrap()
}
