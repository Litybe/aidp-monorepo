//! The one MCP server an agent session gets: `aidp mcp hub`, bound to the session.

use crate::models::constants::flow_execution::{AIDP_BIN_ENV, GATEWAY_URL_ENV, UI_TOKEN_ENV};
use crate::models::constants::mcp_hub::*;
use crate::rag_mcp::variable;
use crate::sessions::StartRequest;
use aidp_agents::{McpConfiguration, McpServerConfig, McpTransport, PermissionMode};
use std::collections::BTreeMap;
use std::path::Path;

/// False when the launch turns MCP off or imposes its own servers.
pub(crate) fn wanted(request: &StartRequest) -> bool {
    request.mcp_config_id.is_none()
        && request.mcp_servers.is_none()
        && request.strict_mcp_config != Some(true)
}

/// The hub tools an unattended session runs without asking; a plan-mode one only searches.
pub(crate) fn allowed_tools(mode: PermissionMode) -> Vec<String> {
    let tools: &[&str] = if mode == PermissionMode::Plan {
        &[SEARCH_TOOL]
    } else {
        &ALLOWED_TOOLS
    };
    tools.iter().map(|tool| tool.to_string()).collect()
}

/// The stdio hub of session `session`; `None` without an aidp binary.
pub(crate) fn configuration(
    environment: &[(String, String)],
    session: &str,
    cwd: &Path,
) -> Option<McpConfiguration> {
    let binary = variable(environment, AIDP_BIN_ENV)?;
    let mut args: Vec<String> = SUBCOMMAND_ARGS.iter().map(|arg| arg.to_string()).collect();
    args.extend([SESSION_FLAG.to_string(), session.to_string()]);
    args.extend([CWD_FLAG.to_string(), cwd.to_string_lossy().into_owned()]);
    if let Some(url) = variable(environment, GATEWAY_URL_ENV) {
        args.extend([DAEMON_URL_FLAG.to_string(), url.to_string()]);
    }
    let env: BTreeMap<String, String> = variable(environment, UI_TOKEN_ENV)
        .map(|token| (UI_TOKEN_ENV.to_string(), token.to_string()))
        .into_iter()
        .collect();
    Some(McpConfiguration {
        servers: vec![McpServerConfig {
            name: SERVER_NAME.to_string(),
            transport: McpTransport::Stdio,
            url: None,
            headers: BTreeMap::new(),
            command: Some(binary.to_string()),
            args,
            env,
        }],
        environment: BTreeMap::new(),
    })
}

#[cfg(test)]
#[path = "../tests/unit/mcp_hub_launch_tests.rs"]
mod tests;
