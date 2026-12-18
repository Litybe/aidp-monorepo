use super::BridgeFailure;
use serde::Deserialize;

/// The result file the editor bridge writes for one test request.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct BridgeTestResult {
    pub total: u64,
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
    pub failures: Vec<BridgeFailure>,
    pub error: Option<String>,
}
