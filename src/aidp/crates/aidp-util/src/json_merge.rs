//! Deep merge of two JSON documents.

use serde_json::Value;

/// Overlays `patch` on `target`: objects merge key by key, any other value replaces.
pub fn merge_json(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(target), Value::Object(patch)) => {
            for (key, child) in patch {
                match target.get_mut(key) {
                    Some(slot) => merge_json(slot, child),
                    None => {
                        target.insert(key.clone(), child.clone());
                    }
                }
            }
        }
        (slot, patch) => *slot = patch.clone(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/json_merge_tests.rs"]
mod tests;
