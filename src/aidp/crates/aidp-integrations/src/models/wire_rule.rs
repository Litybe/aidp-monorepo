//! One rule applying to a branch.

use crate::models::wire_rule_parameters::WireRuleParameters;
use serde::Deserialize;

/// One rule applying to a branch.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct WireRule {
    #[serde(rename = "type", deserialize_with = "crate::lenient::value")]
    pub kind: Option<String>,
    #[serde(deserialize_with = "crate::lenient::value")]
    pub parameters: Option<WireRuleParameters>,
}
