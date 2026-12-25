use aidp_agents::RateWindowSignal;

use crate::models::RateLimitInfo;

/// Normalized quota signals extracted for one configured provider from a quota probe report.
#[derive(Debug, Clone)]
pub struct EvaluatedProviderQuota {
    pub provider: String,
    pub rate_limit: Option<RateLimitInfo>,
    pub monthly_cap: Option<RateWindowSignal>,
    pub shared_subscription: bool,
}
