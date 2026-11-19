use serde::{Deserialize, Serialize};

/// Result of `memory prune`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PruneReport {
    pub chunks: usize,
    pub files: usize,
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub vacuumed: bool,
}
