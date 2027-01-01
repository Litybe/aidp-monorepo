use serde::{Deserialize, Serialize};

/// State of the pull request of a session's branch; `unknown` when it cannot be read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum SessionPrState {
    Open,
    Merged,
    Closed,
    #[default]
    #[serde(other)]
    Unknown,
}
