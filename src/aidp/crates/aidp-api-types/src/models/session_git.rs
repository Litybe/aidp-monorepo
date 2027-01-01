use crate::models::session_pr::{SessionPr, SessionPrChecks};
use serde::{Deserialize, Serialize};

/// CI of a session branch's head commit, with or without a pull request.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionCi {
    #[serde(flatten)]
    pub checks: SessionPrChecks,
    pub url: Option<String>,
}

/// Git context of a session's `cwd`, as shown in the session header.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionGit {
    /// `None` outside a repository or on a detached head.
    pub branch: Option<String>,
    pub is_worktree: bool,
    pub worktree_root: Option<String>,
    pub ci: Option<SessionCi>,
    pub pr: Option<SessionPr>,
    /// Commits ahead of the upstream branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahead: Option<u32>,
    /// Commits behind the upstream branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<u32>,
}

#[cfg(test)]
#[path = "../../tests/unit/session_git_tests.rs"]
mod tests;
