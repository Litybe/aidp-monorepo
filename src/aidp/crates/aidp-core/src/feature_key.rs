//! The feature a run belongs to, read from its inputs.

use crate::models::constants::run_inputs::{
    INPUT_FEATURE, INPUT_JIRA_KEY, INPUT_JIRA_KEYS, INPUT_TARGET, INPUT_TARGETS,
};
use crate::vault::sanitize_segment;
use std::collections::BTreeMap;

/// The human-facing **feature** identifier for a run, derived from its inputs.
pub fn feature_key(inputs: &BTreeMap<String, serde_json::Value>) -> Option<String> {
    if let Some(seg) = inputs
        .get(INPUT_FEATURE)
        .and_then(|v| v.as_str())
        .and_then(sanitize_segment)
    {
        return Some(seg);
    }
    for list_key in [INPUT_JIRA_KEYS, INPUT_TARGETS] {
        if let Some(arr) = inputs.get(list_key).and_then(|v| v.as_array()) {
            let mut keys: Vec<String> = arr
                .iter()
                .filter_map(|v| v.as_str())
                .filter_map(sanitize_segment)
                .collect();
            keys.sort();
            keys.dedup();
            match keys.len() {
                0 => continue,
                1 => return Some(keys.remove(0)),
                n => {
                    let joined = keys.join("+");
                    return Some(if joined.len() <= 64 && n <= 4 {
                        joined
                    } else {
                        format!("{}+{}more", keys[0], n - 1)
                    });
                }
            }
        }
    }
    for single_key in [INPUT_TARGET, INPUT_JIRA_KEY] {
        if let Some(seg) = inputs
            .get(single_key)
            .and_then(|v| v.as_str())
            .and_then(sanitize_segment)
        {
            return Some(seg);
        }
    }
    None
}
