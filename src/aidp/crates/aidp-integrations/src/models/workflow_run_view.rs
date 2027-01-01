//! `gh run view --json status,conclusion,headSha,url`.

use crate::models::enums::workflow_conclusion::WorkflowConclusion;
use crate::models::enums::workflow_status::WorkflowStatus;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunView {
    pub status: WorkflowStatus,
    #[serde(default)]
    pub conclusion: Option<WorkflowConclusion>,
    #[serde(default)]
    pub head_sha: String,
    #[serde(default)]
    pub url: String,
}
