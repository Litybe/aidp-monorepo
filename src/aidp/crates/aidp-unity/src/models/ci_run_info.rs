use serde::{Deserialize, Serialize};

/// The `run.json` of a CI test run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CiRunInfo {
    pub run_id: String,
    pub repository: String,
    pub branch: String,
    pub url: String,
    pub started_at: String,
}
