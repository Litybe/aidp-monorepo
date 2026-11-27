use serde::Deserialize;

use super::rule_input::RuleInput;

/// The routing block of a `PUT`; a threshold left out takes its default.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RoutingInput {
    pub default: Vec<String>,
    pub rules: Vec<RuleInput>,
    pub claude_max_utilization: Option<f64>,
    pub cooldown_minutes: Option<i64>,
}
