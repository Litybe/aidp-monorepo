use serde::Serialize;

/// The newest run of the test workflow on the branch of the pull request.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PrTestRun {
    pub run_id: u64,
    pub url: String,
    pub status: String,
    pub conclusion: String,
    pub head_sha: String,
    pub up_to_date: bool,
}
