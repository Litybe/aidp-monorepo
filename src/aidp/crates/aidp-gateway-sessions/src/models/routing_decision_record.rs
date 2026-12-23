use aidp_agents::{ProviderAvailability, RouteKind};
use serde::{Deserialize, Serialize};

use super::enums::routing_event::RoutingEvent;

/// One `decision` line of the routing log: the request, the matched rule, the chain and the pick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingDecisionRecord {
    pub event: RoutingEvent,
    pub decision_id: String,
    pub at: String,
    pub kind: RouteKind,
    pub role: String,
    pub tier: Option<String>,
    pub template: Option<String>,
    pub stage: Option<String>,
    pub prompt_chars: usize,
    pub rule: String,
    pub chain: Vec<String>,
    pub skipped: Vec<ProviderAvailability>,
    pub chosen: String,
    pub none_available: bool,
    pub session_id: Option<String>,
    pub run_id: Option<String>,
}
