use serde::{Deserialize, Serialize};

/// When the launcher applies a downloaded package: once the daemon is idle, or at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum UpdateWhen {
    #[default]
    Idle,
    Now,
}
