use serde::{Deserialize, Serialize};

/// Checks of a session branch's PR: the verdict and what holds it back.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionPrChecks {
    /// `none`, `pending`, `passed` or `failed`.
    pub verdict: String,
    /// Names of the failing checks.
    pub failed: Vec<String>,
    /// Number of checks still running.
    pub pending: u32,
}

/// The pull request of a session's branch, as shown in the session header.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionPr {
    pub branch: String,
    pub number: u32,
    pub url: Option<String>,
    pub title: Option<String>,
    /// `open`, `merged`, `closed` or `unknown`.
    pub state: String,
    pub is_draft: bool,
    pub checks: SessionPrChecks,
    pub mergeable: String,
    pub merge_state_status: String,
    /// An open PR whose merge gate fails.
    pub blocked: bool,
    pub blocked_reason: Option<String>,
}
