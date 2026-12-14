use serde::{Deserialize, Serialize};

/// Git snapshot of a session worktree captured before a user turn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionCheckpoint {
    pub turn: u32,
    pub sha: String,
    pub ref_name: String,
    pub created_at: String,
    pub label: String,
}
