use serde::{Deserialize, Serialize};

/// Reply of `GET /api/git/branches`: the local branches, the checked out one first, then those only origin has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBranchesResponse {
    pub is_repo: bool,
    pub current: Option<String>,
    pub branches: Vec<String>,
    pub remote_branches: Vec<String>,
    /// Where a new worktree starts when the request names no `base`.
    pub default_branch: Option<String>,
}
