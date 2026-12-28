use super::PrTestRun;
use std::collections::BTreeMap;

/// What was read from GitHub for one pull request; file contents are keyed by file stem.
#[derive(Debug, Clone, Default)]
pub struct PrTestsInput {
    pub pr: u64,
    pub head_sha: String,
    pub run: Option<PrTestRun>,
    pub reports: BTreeMap<String, String>,
    /// `None` when the log artifact is missing.
    pub logs: Option<BTreeMap<String, String>>,
    pub issues: Vec<u64>,
    pub test_rounds: u64,
}
