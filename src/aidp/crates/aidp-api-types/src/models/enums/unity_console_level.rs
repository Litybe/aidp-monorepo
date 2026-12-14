use serde::{Deserialize, Serialize};

/// Severity of one Unity console entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum UnityConsoleLevel {
    Error,
    Warning,
    Log,
}
