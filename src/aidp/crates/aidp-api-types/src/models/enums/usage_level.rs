use serde::{Deserialize, Serialize};

use crate::models::constants::usage_level::{CRITICAL_USED_FRACTION, WARN_USED_FRACTION};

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

impl UsageLevel {
    /// The level of a window whose used fraction (0..1) is `used`.
    pub fn of_used(used: f64) -> Self {
        if used >= CRITICAL_USED_FRACTION {
            Self::Critical
        } else if used >= WARN_USED_FRACTION {
            Self::Warn
        } else {
            Self::Ok
        }
    }
}
