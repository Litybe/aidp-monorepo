use std::sync::Arc;

use aidp_agents::{models::agent_spec::AgentSpec, AgentProvider, RoutingDecision};

use aidp_gateway_base::models::session_record::SessionRecord;

/// A launch ready for admission: the session to record and what starts its agent.
pub struct LaunchCandidate {
    pub record: SessionRecord,
    pub workspace_key: String,
    pub agent_spec: AgentSpec,
    pub provider: Arc<dyn AgentProvider>,
    pub decision: Option<RoutingDecision>,
}
