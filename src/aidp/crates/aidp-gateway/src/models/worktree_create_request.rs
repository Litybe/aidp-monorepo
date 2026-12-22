use crate::models::worktree_pr_target::WorktreePrTarget;
use serde::{Deserialize, Serialize};

/// Body of `POST /api/worktrees/create`: a branch worktree of the repository at `path`,
/// or the PR worktree when `pr` is set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeCreateRequest {
    pub path: String,
    pub branch: String,
    #[serde(default)]
    pub base: Option<String>,
    #[serde(default)]
    pub pr: Option<WorktreePrTarget>,
}
