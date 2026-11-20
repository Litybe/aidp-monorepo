use serde::{Deserialize, Serialize};

/// Reply of `GET /api/git/branches`: the local branches, the checked out one first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBranchesResponse {
    pub is_repo: bool,
    pub current: Option<String>,
    pub branches: Vec<String>,
}
