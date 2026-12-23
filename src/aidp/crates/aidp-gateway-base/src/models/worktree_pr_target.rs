use serde::{Deserialize, Serialize};

/// Pull request target for `POST /api/worktrees/create`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreePrTarget {
    pub repo: String,
    pub number: u64,
}
