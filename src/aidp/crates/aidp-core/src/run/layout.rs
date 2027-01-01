//! Run directory layout, feature keys, load and save.

use crate::pipeline::Pipeline;
use crate::vault::sanitize_segment;
use std::collections::BTreeMap;

pub const INPUT_TARGET: &str = "target";
pub const INPUT_JIRA_KEY: &str = "jira_key";
pub const INPUT_FEATURE: &str = "feature";
pub const INPUT_JIRA_KEYS: &str = "jira_keys";
pub const INPUT_TARGETS: &str = "targets";
pub const INPUT_ROUTE: &str = "route";
pub const INPUT_TRACK: &str = "track";
pub const INPUT_PROMPT: &str = "prompt";
/// Folder of the runs that name no ticket or feature.
pub const NO_TICKET_SEGMENT: &str = "_no-ticket";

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

/// Filesystem-safe grouping segment for a run's shared root.
pub(super) fn ticket_segment(
    inputs: &BTreeMap<String, serde_json::Value>,
    pipe: Option<&Pipeline>,
) -> String {
    feature_key(inputs)
        .or_else(|| {
            pipe.and_then(|p| p.inputs.get(INPUT_FEATURE))
                .and_then(|spec| spec.default.as_ref())
                .and_then(|v| v.as_str())
                .and_then(crate::vault::sanitize_segment)
        })
        .unwrap_or_else(|| NO_TICKET_SEGMENT.to_string())
}
