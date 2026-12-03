use aidp_agents::ExternalSessionSummary;
use serde::{Deserialize, Serialize};

/// One persisted scan result: a transcript path, its mtime and size, and its summary.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCacheRecord {
    pub path: String,
    pub mtime_nanos: u64,
    pub size: u64,
    pub summary: Option<ExternalSessionSummary>,
}
