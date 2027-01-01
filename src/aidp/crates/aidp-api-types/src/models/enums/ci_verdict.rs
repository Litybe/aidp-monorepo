use serde::{Deserialize, Serialize};

/// Verdict over the checks of a branch; `unknown` when they cannot be read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum CiVerdict {
    None,
    Pending,
    Passed,
    Failed,
    #[default]
    #[serde(other)]
    Unknown,
}
