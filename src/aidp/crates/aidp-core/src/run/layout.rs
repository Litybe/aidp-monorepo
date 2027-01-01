//! Grouping folder of the runs of one ticket or feature.

use crate::feature_key::feature_key;
use crate::models::constants::run_inputs::{INPUT_FEATURE, NO_TICKET_SEGMENT};
use crate::models::pipeline::Pipeline;
use std::collections::BTreeMap;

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
