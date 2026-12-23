use aidp_agents::models::routing_rule::RoutingRule;
use serde::Serialize;

/// The routing matrix of the settings page, thresholds always carrying their effective value.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "ProviderRouting"))]
#[serde(rename_all = "camelCase")]
pub struct RoutingView {
    pub default: Vec<String>,
    pub rules: Vec<RoutingRule>,
    pub max_utilization: f64,
    pub cooldown_minutes: u64,
}
