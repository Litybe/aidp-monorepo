use aidp_agents::RateWindowSignal;

use aidp_gateway_base::models::rate_limit_info::RateLimitInfo;

/// Live quota inputs of one provider evaluated by the multi-provider budget guard.
#[derive(Debug, Clone)]
pub struct ProviderBudgetInput {
    pub provider: String,
    pub on_subscription: bool,
    pub rate_limit: Option<RateLimitInfo>,
    pub monthly_cap: Option<RateWindowSignal>,
    pub cooldown_until_ms: Option<i64>,
    pub unreflected: usize,
}
