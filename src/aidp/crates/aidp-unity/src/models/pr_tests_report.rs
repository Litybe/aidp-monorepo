use super::{PrPlatformReport, PrScenarioResult, PrTestRun};
use serde::Serialize;

/// The CI test verdict of a pull request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrTestsReport {
    pub pr: u64,
    pub head_sha: String,
    pub run: Option<PrTestRun>,
    pub passed: bool,
    pub platforms: Vec<PrPlatformReport>,
    pub scenarios: Vec<PrScenarioResult>,
    pub logs_available: bool,
    pub test_rounds: u64,
}
