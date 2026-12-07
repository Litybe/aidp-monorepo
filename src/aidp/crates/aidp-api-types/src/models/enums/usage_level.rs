use serde::{Deserialize, Serialize};

/// How close a subscription window is to its limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum UsageLevel {
    #[default]
    Ok,
    Warn,
    Critical,
}
