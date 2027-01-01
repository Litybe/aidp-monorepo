use std::sync::Arc;

use aidp_agents::{models::agent_spec::AgentSpec, AgentProvider};

use crate::projects::Project;
use aidp_gateway_base::models::{origin::Origin, workspace::Workspace};

/// What the record of a new session holds that its request does not.
pub struct RecordFacts<'a> {
    pub id: &'a str,
    pub project: &'a Project,
    pub engine: &'a str,
    pub provider: &'a Arc<dyn AgentProvider>,
    pub agent_spec: &'a AgentSpec,
    pub chain_depth: Option<u32>,
    pub prompt: &'a str,
    pub origin: &'a Origin,
    pub workspace: &'a Workspace,
    pub warnings: Vec<String>,
}
