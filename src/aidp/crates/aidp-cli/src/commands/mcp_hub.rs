//! `aidp mcp hub`: one stdio MCP server in front of the MCP servers of the harness configs.

use super::mcp::stdio::{serve, text_result, McpToolServer};
use super::mcp_hub_daemon::DaemonHubSession;
use crate::models::command_output::CommandOutput;
use crate::models::constants::mcp_hub::*;
use crate::models::constants::mcp_rag::{CODE_INVALID_PARAMS, UNKNOWN_TOOL};
use crate::models::hub_arguments::HubArguments;
use crate::models::tool_spec::ToolSpec;
use aidp_agents::models::constants::mcp::HUB_SERVER_NAME as HUB_SERVER;
use aidp_agents::models::json_rpc_response::JsonRpcResponse;
use aidp_core::process_runner::OsProcessRunner;
use aidp_daemon_client::gateway_url;
use aidp_gateway::mcp_hub::McpHub;
use aidp_gateway::mcp_upstream::SystemConnector;
use aidp_util::env::ui_token;
use serde::Serialize;
use serde_json::Value;
use std::cell::RefCell;
use std::path::PathBuf;

struct McpHubMcpServer<'a> {
    hub: RefCell<McpHub<'a>>,
}

fn pretty(id: Value, reply: Result<impl Serialize, String>) -> JsonRpcResponse {
    match reply.and_then(|reply| serde_json::to_string(&reply).map_err(|error| error.to_string())) {
        Ok(text) => text_result(id, text, false),
        Err(message) => text_result(id, message, true),
    }
}

impl McpToolServer for McpHubMcpServer<'_> {
    const NAME: &'static str = SERVER_NAME;
    const TOOLS: &'static [ToolSpec] = &TOOLS;

    fn call_tool(&self, id: Value, name: String, arguments: Value) -> JsonRpcResponse {
        let parsed = match arguments {
            Value::Null => Ok(HubArguments::default()),
            arguments => serde_json::from_value(arguments),
        };
        let arguments: HubArguments = match parsed {
            Ok(arguments) => arguments,
            Err(error) => {
                return JsonRpcResponse::error(id, CODE_INVALID_PARAMS, error.to_string())
            }
        };
        let mut hub = self.hub.borrow_mut();
        let server = arguments.server.as_deref().unwrap_or_default();
        match name.as_str() {
            TOOL_SEARCH => pretty(
                id,
                hub.search(arguments.query.as_deref(), arguments.server.as_deref()),
            ),
            TOOL_ENABLE => pretty(id, hub.enable(server)),
            TOOL_CALL => {
                let tool = arguments.tool.as_deref().unwrap_or_default();
                match hub.call(server, tool, arguments.arguments) {
                    Ok(result) => JsonRpcResponse::result(id, result),
                    Err(message) => text_result(id, message, true),
                }
            }
            _ => JsonRpcResponse::error(id, CODE_INVALID_PARAMS, UNKNOWN_TOOL),
        }
    }
}

/// Runs `aidp mcp hub` until stdin closes; the daemon decides what the session may use.
pub fn run(
    session: Option<String>,
    daemon_url: Option<String>,
    cwd: Option<PathBuf>,
) -> anyhow::Result<CommandOutput> {
    let cwd = match cwd {
        Some(cwd) => cwd,
        None => std::env::current_dir()?,
    };
    let mut definitions = aidp_gateway::mcp_hub_catalog::definitions(Some(&cwd));
    definitions.remove(HUB_SERVER);
    let grants = DaemonHubSession {
        base_url: gateway_url(daemon_url.as_deref()),
        token: ui_token(),
        session,
        enabled: Default::default(),
    };
    let connector = SystemConnector {
        runner: &OsProcessRunner,
    };
    let server = McpHubMcpServer {
        hub: RefCell::new(McpHub::new(definitions, &grants, &connector)),
    };
    serve(std::io::stdin().lock(), std::io::stdout().lock(), &server)?;
    Ok(CommandOutput::empty())
}
