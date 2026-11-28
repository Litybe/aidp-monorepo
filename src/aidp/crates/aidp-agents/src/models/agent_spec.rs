use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use super::enums::permission_mode::PermissionMode;

/// Everything a provider needs to start one agent, in provider-neutral terms.
#[derive(Debug, Clone, Default)]
pub struct AgentSpec {
    pub work_dir: PathBuf,
    /// The first user message; sent once the agent is up.
    pub prompt: String,
    /// System-prompt additions.
    pub persona: Option<String>,
    /// The resolved model id.
    pub model: Option<String>,
    pub effort: Option<String>,
    pub permission_mode: PermissionMode,
    /// Never relays a permission prompt: what is not allowed is refused at once.
    pub headless: bool,
    /// The provider session to continue.
    pub resume_session_id: Option<String>,
    pub max_budget_usd: Option<f64>,
    /// Tool rules in the provider's own syntax, granted without asking.
    pub allowed_tools: Vec<String>,
    pub denied_shell_commands: Vec<String>,
    pub denied_mcp_tools: BTreeMap<String, Vec<String>>,
    pub add_dirs: Vec<PathBuf>,
    pub env: BTreeMap<String, String>,
    pub strict_mcp_config: Option<bool>,
    pub mcp_servers: Option<Vec<serde_json::Value>>,
    pub mcp_configuration: Option<Arc<super::mcp_configuration::McpConfiguration>>,
    /// Servers added next to the user's own: unlike `mcp_configuration`, never makes the config strict.
    pub additional_mcp_configuration: Option<Arc<super::mcp_configuration::McpConfiguration>>,
    /// The agent may ask its owner questions: the provider must relay them, in any mode.
    pub ask_questions: bool,
    /// The provider applies its own deny rules for an unattended session.
    pub autonomous: bool,
    /// The one branch an autonomous agent may push.
    pub allowed_push_branch: Option<String>,
}
