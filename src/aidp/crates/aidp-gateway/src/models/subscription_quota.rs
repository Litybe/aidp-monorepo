use serde::{Deserialize, Serialize};

use super::subscription_window::SubscriptionWindow;

/// The quota of one subscription (`claude`, `antigravity`) aggregated over every source that reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionQuota {
    pub subscription: String,
    pub five_hour: Option<SubscriptionWindow>,
    pub weekly: Option<SubscriptionWindow>,
    pub error: Option<String>,
}
