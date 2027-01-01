use std::sync::Arc;

use aidp_agents::{AgentProvider, AgentSpec, RoutingDecision};

use crate::models::SessionRecord;

/// A launch ready for admission: the session to record and what starts its agent.
pub struct LaunchCandidate {
    pub record: SessionRecord,
    pub workspace_key: String,
    pub agent_spec: AgentSpec,
    pub provider: Arc<dyn AgentProvider>,
    pub decision: Option<RoutingDecision>,
}
