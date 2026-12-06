use serde::{Deserialize, Serialize};

use super::rate_limit_window::RateLimitWindow;

/// The five-hour and seven-day windows of a Claude subscription, as the rate-limit snapshot holds them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaSubscription {
    pub five_hour: Option<RateLimitWindow>,
    pub seven_day: Option<RateLimitWindow>,
}
