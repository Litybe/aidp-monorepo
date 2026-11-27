use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::enums::permission_policy::PermissionPolicy;

/// Everything a provider needs to start one agent; `extra_args` is an opaque argv tail.
#[derive(Debug, Clone, Default)]
pub struct AgentSpec {
    pub work_dir: PathBuf,
    pub prompt: String,
    pub persona: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Reserved: no provider reads this field yet.
    pub allowed_tools: Vec<String>,
    /// Reserved: no provider reads this field yet.
    pub denied_tools: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub permission_policy: PermissionPolicy,
    /// Reserved: no provider reads this field yet.
    pub timeout: Option<Duration>,
    /// Reserved: no provider reads this field yet.
    pub budget_tokens: Option<u64>,
    pub extra_args: Vec<String>,
    /// Aidp permission mode the agent runs in; providers that do not read `extra_args` map it.
    pub permission_mode: Option<String>,
    /// Directories the agent may use besides `work_dir`.
    pub add_dirs: Vec<PathBuf>,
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
}
