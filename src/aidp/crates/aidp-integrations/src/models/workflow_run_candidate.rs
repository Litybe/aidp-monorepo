//! One run of `gh run list --commit <sha> --json ...`, a candidate for reuse.

use crate::models::enums::workflow_conclusion::WorkflowConclusion;
use crate::models::enums::workflow_status::WorkflowStatus;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunCandidate {
    pub database_id: u64,
    #[serde(default)]
    pub workflow_name: String,
    #[serde(default)]
    pub status: WorkflowStatus,
    #[serde(default)]
    pub conclusion: WorkflowConclusion,
    #[serde(default)]
    pub head_sha: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub created_at: String,
}
