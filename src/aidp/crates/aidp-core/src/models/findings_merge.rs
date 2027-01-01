use crate::findings::{Check, Finding};
use std::collections::BTreeMap;

/// What a findings merge has accumulated over the axes read so far.
#[derive(Default)]
pub(crate) struct FindingsMerge {
    pub(crate) merge_log: Vec<String>,
    pub(crate) findings: Vec<Finding>,
    /// `(file, line, normalized title)` to index in `findings`; a finding without both file and line never enters.
    pub(crate) dedup_index: BTreeMap<(String, i64, String), usize>,
    /// Check id to every `(axis, check)` that reported on it, in input order.
    pub(crate) checks_by_id: BTreeMap<String, Vec<(String, Check)>>,
    pub(crate) merged_ids: BTreeMap<String, String>,
    pub(crate) run_id: Option<String>,
    pub(crate) iter: Option<u32>,
    pub(crate) degraded_axes: Vec<String>,
}
