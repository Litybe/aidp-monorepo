use serde::{Deserialize, Serialize};

use super::routing_conditions::RoutingConditions;

/// One rule of the matrix: a name, the conditions, and the provider chain it selects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoutingRule {
    pub name: String,
    #[serde(default)]
    pub when: RoutingConditions,
    #[serde(rename = "use")]
    pub use_chain: Vec<String>,
}
