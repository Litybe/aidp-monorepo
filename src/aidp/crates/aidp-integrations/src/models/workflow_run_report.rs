//! Outputs of a finished workflow run.

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct WorkflowRunReport {
    pub run_id: u64,
    pub url: String,
    pub conclusion: String,
    pub head_sha: String,
    pub passed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact: Option<Value>,
}
