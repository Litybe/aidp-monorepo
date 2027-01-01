use std::collections::{BTreeMap, HashSet};

use aidp_agents::RateWindowSignal;

use aidp_gateway_base::models::rate_limit_info::RateLimitInfo;

/// What the session manager remembers for routing: cooldown ends, the last quotas each provider
/// reported, the providers the budget holds with their reopening (ms), and auto-routed live sessions.
#[derive(Debug, Default)]
pub struct RoutingState {
    pub cooldowns: BTreeMap<String, i64>,
    pub rate_limits: BTreeMap<String, RateLimitInfo>,
    pub monthly_caps: BTreeMap<String, RateWindowSignal>,
    pub budget_holds: BTreeMap<String, i64>,
    pub routed: HashSet<String>,
    pub quota_failed: HashSet<String>,
}
