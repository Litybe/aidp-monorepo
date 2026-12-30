use serde::{Deserialize, Serialize};

/// Where one test of a CI run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum CiTestStatus {
    Pending,
    Running,
    Passed,
    Failed,
    Skipped,
}
