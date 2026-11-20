use serde::{Deserialize, Serialize};

/// Reply of `POST /api/worktrees/create`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeCreateResponse {
    pub path: String,
    pub branch: String,
}
