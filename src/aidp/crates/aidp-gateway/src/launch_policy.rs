//! The launch policy every provider shares: MCP definitions and deny rules the host accepts.

use aidp_agents::{AgentError, AgentSpec};

/// Refuses an invalid MCP configuration, inline server definitions and an unsafe deny rule.
pub(crate) fn validate_policy_spec(spec: &AgentSpec) -> Result<(), AgentError> {
    use crate::models::constants::{flow_execution, launch_policy};
    if let Some(configuration) = &spec.mcp_configuration {
        configuration.validate()?;
    }
    if spec
        .mcp_servers
        .as_ref()
        .is_some_and(|servers| !servers.is_empty())
    {
        return Err(AgentError::Config(
            flow_execution::UNSUPPORTED_MCP_DEFINITIONS.to_string(),
        ));
    }
    let safe = |value: &str| {
        !value.trim().is_empty()
            && value.chars().all(|character| {
                character.is_ascii_alphanumeric()
                    || matches!(character, ' ' | '-' | '_' | '.' | '/')
            })
    };
    if spec
        .denied_shell_commands
        .iter()
        .any(|command| !safe(command))
        || spec.denied_mcp_tools.iter().any(|(server, tools)| {
            // `*` alone denies every tool of the server.
            !safe(server) || tools.iter().any(|tool| tool != "*" && !safe(tool))
        })
    {
        return Err(AgentError::Config(
            launch_policy::INVALID_DENY_RULE.to_string(),
        ));
    }
    Ok(())
}
