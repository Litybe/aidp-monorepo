use std::collections::{BTreeMap, HashSet};

use aidp_agents::RateWindowSignal;

use crate::models::RateLimitInfo;

/// What the session manager remembers for routing: cooldown ends, the last rate-limit snapshot
/// each provider reported, monthly cap signals, and auto-routed live sessions.
#[derive(Debug, Default)]
pub struct RoutingState {
    pub cooldowns: BTreeMap<String, i64>,
    pub rate_limits: BTreeMap<String, RateLimitInfo>,
    pub monthly_caps: BTreeMap<String, RateWindowSignal>,
    pub routed: HashSet<String>,
    pub quota_failed: HashSet<String>,
}
