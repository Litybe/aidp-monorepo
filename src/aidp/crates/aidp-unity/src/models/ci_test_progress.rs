use super::enums::CiTestStatus;
use serde::{Deserialize, Serialize};

/// One test and what is known of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CiTestProgress {
    pub name: String,
    pub group: String,
    pub status: CiTestStatus,
    pub seconds: f64,
    pub message: Option<String>,
    pub stack: Option<String>,
    /// Failed, then passed on a rerun.
    pub flaky: bool,
}
