use serde::{Deserialize, Serialize};

/// Body of `POST /api/worktrees/create`: a branch worktree of the repository at `path`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeCreateRequest {
    pub path: String,
    pub branch: String,
    #[serde(default)]
    pub base: Option<String>,
}
