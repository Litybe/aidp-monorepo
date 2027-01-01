use serde::{Deserialize, Serialize};

use super::enums::routing_event::RoutingEvent;
use aidp_gateway_base::models::enums::session_status::SessionStatus;

/// One `outcome` line of the routing log: how the session of a decision ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingOutcomeRecord {
    pub event: RoutingEvent,
    pub decision_id: String,
    pub at: String,
    pub session_id: String,
    pub provider: String,
    pub outcome: SessionStatus,
    pub quota_error: bool,
    pub exit_code: Option<i32>,
}
