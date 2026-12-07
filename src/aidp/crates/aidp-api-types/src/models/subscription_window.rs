use serde::{Deserialize, Serialize};

use super::enums::usage_level::UsageLevel;

/// One normalized window (five-hour or weekly) of a subscription, the tightest of its sources.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionWindow {
    pub label: String,
    pub window: String,
    pub used_percent: u32,
    pub remaining_fraction: f64,
    /// RFC 3339 instant the window resets; absent when the source reports none.
    pub resets_at: Option<String>,
    pub level: UsageLevel,
}
