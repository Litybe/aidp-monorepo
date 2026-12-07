use serde::{Deserialize, Serialize};

use crate::models::constants::subscription_quotas::{CRITICAL_USED_FRACTION, WARN_USED_FRACTION};

/// How close a subscription window is to its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UsageLevel {
    Ok,
    Warn,
    Critical,
}

impl UsageLevel {
    /// The level of a used fraction (0..1) against the warn and critical thresholds.
    pub fn from_used_fraction(used: f64) -> Self {
        if used >= CRITICAL_USED_FRACTION {
            Self::Critical
        } else if used >= WARN_USED_FRACTION {
            Self::Warn
        } else {
            Self::Ok
        }
    }
}
