//! One run of `gh run list --commit <sha> --json ...`, a candidate for reuse.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunCandidate {
    pub database_id: u64,
    #[serde(default)]
    pub workflow_name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub conclusion: String,
    #[serde(default)]
    pub head_sha: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub created_at: String,
}
