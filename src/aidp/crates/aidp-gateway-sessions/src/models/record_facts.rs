use std::sync::Arc;

use aidp_agents::{AgentProvider, AgentSpec};

use crate::models::{Origin, Workspace};
use crate::projects::Project;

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
