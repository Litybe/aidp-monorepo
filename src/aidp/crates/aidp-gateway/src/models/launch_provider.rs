use std::sync::Arc;

use aidp_agents::{AgentProvider, RoutingDecision};

/// The provider a launch runs on, its concrete model and, for `auto`, the decision that chose it.
pub struct LaunchProvider {
    pub provider: Arc<dyn AgentProvider>,
    pub model: Option<String>,
    pub decision: Option<RoutingDecision>,
}
