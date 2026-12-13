use crate::models::diff_hunk::DiffHunk;
use serde::{Deserialize, Serialize};

/// One changed file in a structured PR or branch diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiffFile {
    pub path: String,
    pub previous_path: Option<String>,
    pub status: String,
    pub additions: u32,
    pub deletions: u32,
    pub viewed: bool,
    pub binary: bool,
    pub too_large: bool,
    pub hunks: Vec<DiffHunk>,
}
