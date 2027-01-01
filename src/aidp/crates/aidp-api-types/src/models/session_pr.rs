use crate::models::enums::ci_verdict::CiVerdict;
use crate::models::enums::session_pr_state::SessionPrState;
use serde::{Deserialize, Serialize};

/// Checks of a session branch's PR or head commit: the verdict and what holds it back.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionPrChecks {
    pub verdict: CiVerdict,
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
    pub state: SessionPrState,
    pub is_draft: bool,
    pub checks: SessionPrChecks,
    pub mergeable: String,
    pub merge_state_status: String,
    /// An open PR whose merge gate fails.
    pub blocked: bool,
    pub blocked_reason: Option<String>,
}
