//! `aidp mcp hub`: one stdio MCP server in front of the MCP servers of the harness configs.

use super::mcp_hub_daemon::DaemonHubSession;
use super::mcp_rag::{
    daemon_base_url, non_empty_env, respond_line, serve, text_result, LineHandler,
};
use super::CommandOutput;
use crate::models::constants::mcp_hub::*;
use crate::models::constants::mcp_rag::{CODE_INVALID_PARAMS, UNKNOWN_TOOL};
use crate::models::hub_arguments::HubArguments;
use crate::models::hub_tool_listing::HubToolListing;
use crate::models::hub_tools_list::HubToolsList;
use crate::models::json_rpc_response::JsonRpcResponse;
use crate::models::tool_call_params::ToolCallParams;
use aidp_core::process_runner::OsProcessRunner;
use aidp_gateway::mcp_hub::McpHub;
use aidp_gateway::mcp_hub_session::{LocalHubSession, McpHubSession};
use aidp_gateway::mcp_upstream::SystemConnector;
use aidp_memory::models::constants::remote::ENV_UI_TOKEN;
use serde::Serialize;
use serde_json::Value;
use std::cell::RefCell;
use std::path::PathBuf;

struct McpHubMcpServer<'a> {
    hub: RefCell<McpHub<'a>>,
}

impl LineHandler for McpHubMcpServer<'_> {
    fn handle_line(&self, line: &str) -> Option<String> {
        respond_line(line, SERVER_NAME, &tools_list_result(), &|id, params| {
            self.call_tool(id, params)
        })
    }
}

fn pretty(id: Value, reply: Result<impl Serialize, String>) -> JsonRpcResponse {
    match reply.and_then(|reply| serde_json::to_string(&reply).map_err(|error| error.to_string())) {
        Ok(text) => text_result(id, text, false),
        Err(message) => text_result(id, message, true),
    }
}

impl McpHubMcpServer<'_> {
    fn call_tool(&self, id: Value, params: Value) -> JsonRpcResponse {
        let parsed = serde_json::from_value::<ToolCallParams>(params).and_then(|call| {
            let arguments = match call.arguments {
                Value::Null => HubArguments::default(),
                arguments => serde_json::from_value(arguments)?,
            };
            Ok((call.name, arguments))
        });
        let (name, arguments) = match parsed {
            Ok(parsed) => parsed,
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

fn tools_list_result() -> Value {
    let tools = TOOLS
        .iter()
        .map(|tool| HubToolListing {
            name: tool.name,
            description: tool.description,
            input_schema: serde_json::from_str(tool.schema).unwrap_or(Value::Null),
        })
        .collect();
    serde_json::to_value(HubToolsList { tools }).unwrap_or(Value::Null)
}

/// Runs `aidp mcp hub` until stdin closes; with a session, the daemon decides what is usable.
pub fn run(
    enabled: Vec<String>,
    session: Option<String>,
    daemon_url: Option<String>,
    cwd: Option<PathBuf>,
) -> anyhow::Result<CommandOutput> {
    let cwd = match cwd {
        Some(cwd) => cwd,
        None => std::env::current_dir()?,
    };
    let definitions = aidp_gateway::mcp_hub_catalog::definitions(Some(&cwd));
    let grants: Box<dyn McpHubSession> = match session {
        Some(session) => Box::new(DaemonHubSession {
            base_url: daemon_base_url(daemon_url),
            token: non_empty_env(ENV_UI_TOKEN),
            session,
        }),
        None => Box::new(LocalHubSession::new(&enabled)),
    };
    let connector = SystemConnector {
        runner: &OsProcessRunner,
    };
    let server = McpHubMcpServer {
        hub: RefCell::new(McpHub::new(definitions, grants.as_ref(), &connector)),
    };
    serve(std::io::stdin().lock(), std::io::stdout().lock(), &server)?;
    Ok(CommandOutput::empty())
}
