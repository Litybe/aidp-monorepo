use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::enums::permission_policy::PermissionPolicy;

/// Everything a provider needs to start one agent, as provider-neutral intentions.
/// A provider turns it into its own command line; the engine never builds one.
#[derive(Debug, Clone, Default)]
pub struct AgentSpec {
    pub work_dir: PathBuf,
    pub prompt: String,
    pub persona: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Tools and rules pre-approved without a prompt; never a restriction.
    pub allowed_tools: Vec<String>,
    /// Tools and permission rules the agent must not use; a provider that cannot enforce one says so.
    pub denied_tools: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub permission_policy: PermissionPolicy,
    /// Reserved: no provider reads this field yet.
    pub timeout: Option<Duration>,
    /// Most USD the agent may spend, when set.
    pub budget_usd: Option<f64>,
    /// Aidp permission mode the agent runs in; the only source of a provider's approval mode.
    pub permission_mode: Option<String>,
    /// Directories the agent may use besides `work_dir`.
    pub add_dirs: Vec<PathBuf>,
    /// Provider session to resume.
    pub session_id: Option<String>,
    pub strict_mcp_config: Option<bool>,
    pub mcp_servers: Option<Vec<serde_json::Value>>,
    pub mcp_configuration: Option<Arc<super::mcp_configuration::McpConfiguration>>,
    /// Servers added next to the user's own: unlike `mcp_configuration`, never makes the config strict.
    pub additional_mcp_configuration: Option<Arc<super::mcp_configuration::McpConfiguration>>,
    pub denied_shell_commands: Vec<String>,
    pub denied_mcp_tools: BTreeMap<String, Vec<String>>,
    /// The agent may ask its owner (`AskUserQuestion`): the provider must relay prompts, in any mode.
    pub ask_questions: bool,
    /// The only branch the agent may push to; pushes elsewhere are denied.
    pub push_branch: Option<String>,
}
