//! One run of `gh run list --json databaseId,createdAt`.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunListing {
    pub database_id: u64,
    pub created_at: String,
}
