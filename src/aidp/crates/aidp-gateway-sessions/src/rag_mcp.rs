//! The MCP configuration that gives an agent session the `rag_search` tool of the daemon.

use crate::models::constants::rag_mcp::{
    ALLOWED_TOOL, DAEMON_URL_FLAG, PROJECT_FLAG, SERVER_NAME, SUBCOMMAND_ARGS,
};
use aidp_agents::{models::mcp_configuration::McpConfiguration, McpServerConfig, McpTransport};
use aidp_core::models::knowledge_settings::KnowledgeSettings;
use aidp_core::models::pipeline::Settings;
use aidp_daemon_client::ENV_GATEWAY_URL as GATEWAY_URL_ENV;
use aidp_util::env::{AIDP_BIN_ENV, ENV_UI_TOKEN as UI_TOKEN_ENV};
use std::collections::BTreeMap;

pub(crate) fn variable<'a>(environment: &'a [(String, String)], name: &str) -> Option<&'a str> {
    environment
        .iter()
        .rev()
        .find(|(key, value)| key == name && !value.is_empty())
        .map(|(_, value)| value.as_str())
}

/// The project the `rag` server searches for a run: its own, when the pipeline sets `settings.knowledge`.
pub fn project_of(settings: &Settings, project_id: &str) -> Option<String> {
    KnowledgeSettings::from_settings(settings)
        .enabled
        .then(|| project_id.to_string())
}

/// The `rag_search` tool the host grants next to the user's own rules when a `rag` project is set.
pub(crate) fn allowed_tools(rag_project: Option<&str>) -> Vec<String> {
    rag_project
        .map(|_| ALLOWED_TOOL.to_string())
        .into_iter()
        .collect()
}

/// The stdio server `aidp mcp rag` for `project`, from the session environment; `None` without an aidp binary.
pub(crate) fn configuration(
    environment: &[(String, String)],
    project: &str,
) -> Option<McpConfiguration> {
    let mut args: Vec<String> = SUBCOMMAND_ARGS.iter().map(|arg| arg.to_string()).collect();
    args.extend([PROJECT_FLAG.to_string(), project.to_string()]);
    aidp_stdio_server(SERVER_NAME, args, environment)
}

/// The stdio server `name` running `aidp args`, pointed at the session's daemon; `None` without an
/// aidp binary.
pub(crate) fn aidp_stdio_server(
    name: &str,
    mut args: Vec<String>,
    environment: &[(String, String)],
) -> Option<McpConfiguration> {
    let binary = variable(environment, AIDP_BIN_ENV)?;
    if let Some(url) = variable(environment, GATEWAY_URL_ENV) {
        args.extend([DAEMON_URL_FLAG.to_string(), url.to_string()]);
    }
    let env: BTreeMap<String, String> = variable(environment, UI_TOKEN_ENV)
        .map(|token| (UI_TOKEN_ENV.to_string(), token.to_string()))
        .into_iter()
        .collect();
    Some(McpConfiguration {
        servers: vec![McpServerConfig {
            name: name.to_string(),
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
#[path = "../tests/unit/rag_mcp_tests.rs"]
mod tests;
