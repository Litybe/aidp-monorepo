use serde::{Deserialize, Serialize};

use super::constants::routing::{DEFAULT_COOLDOWN_MINUTES, DEFAULT_MAX_UTILIZATION};
use super::routing_rule::RoutingRule;

/// The `routing` object of config.json: the default chain, the ordered rules and the thresholds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RoutingConfig {
    pub default: Vec<String>,
    pub rules: Vec<RoutingRule>,
    /// Read from `claude_max_utilization` too, the name an earlier release documented; written as `max_utilization`.
    #[serde(alias = "claude_max_utilization")]
    pub max_utilization: f64,
    pub cooldown_minutes: u64,
}

impl Default for RoutingConfig {
    fn default() -> Self {
        Self {
            default: Vec::new(),
            rules: Vec::new(),
            max_utilization: DEFAULT_MAX_UTILIZATION,
            cooldown_minutes: DEFAULT_COOLDOWN_MINUTES,
        }
    }
}
