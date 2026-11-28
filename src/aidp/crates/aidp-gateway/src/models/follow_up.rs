use std::sync::Arc;

use aidp_agents::{AgentProvider, AgentSpec};

/// What a session needs to run its next turn in a new process: the provider and the launch spec.
pub(crate) struct FollowUp {
    pub(crate) provider: Arc<dyn AgentProvider>,
    pub(crate) spec: AgentSpec,
}
