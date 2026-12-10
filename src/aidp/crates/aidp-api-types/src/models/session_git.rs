use crate::models::session_pr::SessionPr;
use serde::{Deserialize, Serialize};

/// CI of a session branch's head commit, with or without a pull request.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionCi {
    /// `none`, `pending`, `passed` or `failed`.
    pub verdict: String,
    /// Names of the failing checks.
    pub failed: Vec<String>,
    /// Number of checks still running.
    pub pending: u32,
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
}
