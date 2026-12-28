use crate::models::workflow_run_candidate::WorkflowRunCandidate;
use std::collections::BTreeMap;

/// The CI test material of a pull request; file contents are keyed by file stem.
#[derive(Debug, Clone, Default)]
pub struct PrTestsFetch {
    pub head_sha: String,
    pub run: Option<WorkflowRunCandidate>,
    pub reports: BTreeMap<String, String>,
    /// `None` when the log artifact is missing or expired.
    pub logs: Option<BTreeMap<String, String>>,
    pub test_rounds: u64,
}
