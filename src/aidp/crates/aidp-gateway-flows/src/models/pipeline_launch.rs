use crate::models::enums::agent_executor::AgentExecutor;
use crate::models::enums::engine::Engine;
use crate::models::mcp_launch_limits::McpLaunchLimits;
use crate::models::ProjectRef;
use std::path::PathBuf;

/// One `pipeline` step to run as a session.
#[derive(Debug, Clone)]
pub struct PipelineLaunch {
    pub key: String,
    pub ticket_key: String,
    pub provider: Option<String>,
    pub permission_mode: Option<String>,
    pub limits: McpLaunchLimits,
    pub step: String,
    pub template: String,
    pub project: ProjectRef,
    pub inputs_file: PathBuf,
    pub auto_approve_gates: Option<Vec<String>>,
    pub autonomous: bool,
    pub headless: bool,
    pub engine: Option<Engine>,
    /// Reasoning effort overriding stage defaults for the whole pipeline run.
    pub effort: Option<String>,
    /// Who launches the agent sessions of the run.
    pub agent_executor: AgentExecutor,
    /// True when the run works in the project's main checkout (flow `workspace: project`): no worktree.
    pub project_checkout: bool,
    /// Id of the flow and the `mcp:` it declares.
    pub flow: String,
    pub flow_mcp: Vec<String>,
}
