use serde::{Deserialize, Serialize};

use super::enums::route_kind::RouteKind;

/// What a routing rule requires: every stated condition must hold, each list matches on any item.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RoutingConditions {
    pub roles: Vec<String>,
    pub tiers: Vec<String>,
    pub kinds: Vec<RouteKind>,
    pub templates: Vec<String>,
    pub stages: Vec<String>,
    pub min_prompt_chars: Option<usize>,
    pub max_prompt_chars: Option<usize>,
    pub keywords: Vec<String>,
}
