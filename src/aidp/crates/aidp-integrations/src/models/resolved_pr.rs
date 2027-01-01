use serde::Serialize;

/// The pull request `gh pr view` resolved; a field GitHub left out is null.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedPr {
    pub base_ref: Option<String>,
    pub head_ref: Option<String>,
    pub head_sha: Option<String>,
    pub is_draft: Option<bool>,
    pub mergeable: Option<String>,
    pub number: u64,
    pub repo: Option<String>,
    pub state: Option<String>,
    pub title: Option<String>,
    pub url: Option<String>,
}
