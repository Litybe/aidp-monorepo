use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use super::constants::launch_policy::{
    DENY_ALL_TOOLS, INVALID_DENY_RULE, PLAIN_RULE_PUNCTUATION, UNSUPPORTED_MCP_DEFINITIONS,
};
use super::enums::agent_error::AgentError;
use super::enums::permission_mode::PermissionMode;

/// Everything a provider needs to start one agent, in provider-neutral terms.
#[derive(Debug, Clone, Default)]
pub struct AgentSpec {
    pub work_dir: PathBuf,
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
    /// When true with `resume_session_id`, branch into a new provider session id.
    pub fork_session: bool,
    pub max_budget_usd: Option<f64>,
    /// Tool rules in the provider's own syntax, granted without asking.
    pub allowed_tools: Vec<String>,
    /// Tool rules the host adds next to `allowed_tools` for a server it added itself.
    pub additional_allowed_tools: Vec<String>,
    /// Inherited environment variables the child must not see, minus any the launch sets itself.
    pub env_remove: Vec<String>,
    pub denied_shell_commands: Vec<String>,
    pub denied_mcp_tools: BTreeMap<String, Vec<String>>,
    pub add_dirs: Vec<PathBuf>,
    pub env: BTreeMap<String, String>,
    pub strict_mcp_config: Option<bool>,
    pub mcp_servers: Option<Vec<serde_json::Value>>,
    pub mcp_configuration: Option<Arc<super::mcp_configuration::McpConfiguration>>,
    /// Servers added next to the user's own: unlike `mcp_configuration`, never makes the config strict.
    pub additional_mcp_configuration: Option<Arc<super::mcp_configuration::McpConfiguration>>,
    /// The session's `hub` server; a provider that cannot inject it ignores it.
    pub mcp_hub: Option<Arc<super::mcp_configuration::McpConfiguration>>,
    /// The agent may ask its owner questions: the provider must relay them, in any mode.
    pub ask_questions: bool,
    /// The provider applies its own deny rules for an unattended session.
    pub autonomous: bool,
    /// The session follows the provider's working-method instructions; the provider owns the text and its injection.
    pub agentic_method: bool,
    /// The one branch an autonomous agent may push.
    pub allowed_push_branch: Option<String>,
}

/// Whether a deny entry forbids the whole MCP server: no tool named, or `*`.
pub fn denies_whole_server(tools: &[String]) -> bool {
    tools.is_empty() || tools.iter().any(|tool| tool == DENY_ALL_TOOLS)
}

fn is_plain_rule(value: &str) -> bool {
    !value.trim().is_empty()
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || PLAIN_RULE_PUNCTUATION.contains(&character)
        })
}

impl AgentSpec {
    /// Refuses MCP server definitions and deny rules carrying permission-pattern syntax, for any provider.
    pub fn validate_policy(&self) -> Result<(), AgentError> {
        if self
            .mcp_servers
            .as_ref()
            .is_some_and(|servers| !servers.is_empty())
        {
            return Err(AgentError::InvalidReply(
                UNSUPPORTED_MCP_DEFINITIONS.to_string(),
            ));
        }
        let denied_mcp_tool = |server: &String, tools: &Vec<String>| {
            !is_plain_rule(server)
                || tools
                    .iter()
                    .any(|tool| tool != DENY_ALL_TOOLS && !is_plain_rule(tool))
        };
        if self
            .denied_shell_commands
            .iter()
            .any(|command| !is_plain_rule(command))
            || self
                .denied_mcp_tools
                .iter()
                .any(|(server, tools)| denied_mcp_tool(server, tools))
        {
            return Err(AgentError::InvalidReply(INVALID_DENY_RULE.to_string()));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/agent_spec_tests.rs"]
mod tests;
