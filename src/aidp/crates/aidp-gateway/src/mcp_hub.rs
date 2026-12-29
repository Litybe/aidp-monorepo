//! The MCP hub of one session: which upstream servers are active, started on first use.

use crate::mcp_upstream::McpConnector;
use crate::models::constants::mcp_hub::*;
use crate::models::enums::mcp_hub_state::McpHubState;
use crate::models::enums::mcp_upstream_error::McpUpstreamError;
use crate::models::mcp_call_params::McpCallParams;
use crate::models::mcp_client_info::McpClientInfo;
use crate::models::mcp_cursor_params::McpCursorParams;
use crate::models::mcp_hub_connection::McpHubConnection;
use crate::models::mcp_hub_definition::McpHubDefinition;
use crate::models::mcp_hub_server::McpHubServer;
use crate::models::mcp_hub_tool::McpHubTool;
use crate::models::mcp_initialize_params::McpInitializeParams;
use crate::models::mcp_tools_page::McpToolsPage;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub struct McpHub<'a> {
    definitions: BTreeMap<String, McpHubDefinition>,
    active: BTreeSet<String>,
    open: BTreeMap<String, McpHubConnection>,
    connector: &'a dyn McpConnector,
}

fn params(value: impl Serialize) -> Result<Value, McpUpstreamError> {
    serde_json::to_value(value).map_err(|_| McpUpstreamError::Rpc(INVALID_REPLY.to_string()))
}

fn start(
    connector: &dyn McpConnector,
    definition: &McpHubDefinition,
) -> Result<McpHubConnection, McpUpstreamError> {
    let mut upstream = connector.connect(&definition.config)?;
    let hello = McpInitializeParams {
        protocol_version: UPSTREAM_PROTOCOL_VERSION,
        capabilities: BTreeMap::new(),
        client_info: McpClientInfo {
            name: UPSTREAM_CLIENT_NAME,
            version: env!("CARGO_PKG_VERSION"),
        },
    };
    upstream.request(METHOD_INITIALIZE, params(hello)?, HANDSHAKE_TIMEOUT)?;
    upstream.notify(METHOD_INITIALIZED)?;
    Ok(McpHubConnection {
        upstream,
        tools: None,
    })
}

fn list_tools(connection: &mut McpHubConnection) -> Result<Vec<McpHubTool>, McpUpstreamError> {
    if let Some(tools) = &connection.tools {
        return Ok(tools.clone());
    }
    let mut tools = Vec::new();
    let mut cursor = None;
    for _ in 0..MAX_TOOL_PAGES {
        let reply = connection.upstream.request(
            METHOD_TOOLS_LIST,
            params(McpCursorParams { cursor })?,
            HANDSHAKE_TIMEOUT,
        )?;
        let page: McpToolsPage = serde_json::from_value(reply)
            .map_err(|_| McpUpstreamError::Rpc(INVALID_REPLY.to_string()))?;
        tools.extend(page.tools);
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    connection.tools = Some(tools.clone());
    Ok(tools)
}

fn matches(tool: &McpHubTool, words: &[String]) -> bool {
    let text = format!(
        "{} {}",
        tool.name,
        tool.description.as_deref().unwrap_or_default()
    )
    .to_lowercase();
    words.iter().all(|word| text.contains(word))
}

impl<'a> McpHub<'a> {
    /// The default server plus `enabled`; an unknown name in `enabled` is ignored.
    pub fn new(
        definitions: BTreeMap<String, McpHubDefinition>,
        enabled: &[String],
        connector: &'a dyn McpConnector,
    ) -> Self {
        let active = enabled
            .iter()
            .map(String::as_str)
            .chain([DEFAULT_ACTIVE_SERVER])
            .filter(|name| definitions.contains_key(*name))
            .map(str::to_string)
            .collect();
        Self {
            definitions,
            active,
            open: BTreeMap::new(),
            connector,
        }
    }

    fn check(&self, server: &str) -> Result<&McpHubDefinition, String> {
        self.definitions
            .get(server)
            .ok_or_else(|| format!("{UNKNOWN_SERVER}: {server}"))
    }

    fn describe(&self, name: &str, definition: &McpHubDefinition) -> McpHubServer {
        let state = if !self.active.contains(name) {
            McpHubState::Inactive
        } else if definition.problem.is_some() {
            McpHubState::ToFix
        } else if self.open.contains_key(name) {
            McpHubState::Running
        } else {
            McpHubState::Active
        };
        McpHubServer {
            name: name.to_string(),
            transport: definition.config.transport,
            state,
            problem: definition.problem.clone(),
            tools: None,
        }
    }

    pub fn enable(&mut self, server: &str) -> Result<McpHubServer, String> {
        self.check(server)?;
        self.active.insert(server.to_string());
        Ok(self.describe(server, self.check(server)?))
    }

    /// Runs `action` on the started connection of an active server; a broken one is dropped.
    fn with_connection<T>(
        &mut self,
        server: &str,
        action: impl FnOnce(&mut McpHubConnection) -> Result<T, McpUpstreamError>,
    ) -> Result<T, String> {
        let held = self.open.remove(server);
        let definition = self.check(server)?;
        if !self.active.contains(server) {
            return Err(format!("{INACTIVE_SERVER}: {server}"));
        }
        if let Some(problem) = &definition.problem {
            return Err(format!("{server}: {problem}"));
        }
        let mut connection = match held {
            Some(connection) => connection,
            None => {
                start(self.connector, definition).map_err(|error| format!("{server}: {error}"))?
            }
        };
        let outcome = action(&mut connection);
        if !matches!(outcome, Err(McpUpstreamError::Transport(_))) {
            self.open.insert(server.to_string(), connection);
        }
        outcome.map_err(|error| format!("{server}: {error}"))
    }

    /// The upstream `tools/call` result, untouched.
    pub fn call(&mut self, server: &str, tool: &str, arguments: Value) -> Result<Value, String> {
        let arguments = match arguments {
            Value::Null => Value::Object(serde_json::Map::new()),
            other => other,
        };
        self.with_connection(server, |connection| {
            connection.upstream.request(
                METHOD_TOOLS_CALL,
                params(McpCallParams {
                    name: tool,
                    arguments,
                })?,
                CALL_TIMEOUT,
            )
        })
    }

    /// Without `query` nor `server`, the servers alone; tools are read from active servers only.
    pub fn search(
        &mut self,
        query: Option<&str>,
        server: Option<&str>,
    ) -> Result<Vec<McpHubServer>, String> {
        if let Some(server) = server {
            self.check(server)?;
        }
        let words: Vec<String> = query
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let names: Vec<String> = self
            .definitions
            .keys()
            .filter(|name| server.is_none_or(|wanted| wanted == name.as_str()))
            .cloned()
            .collect();
        let mut found = Vec::new();
        for name in names {
            let mut tools = None;
            let mut failure = None;
            let wanted = server.is_some() || !words.is_empty();
            if wanted && self.active.contains(&name) {
                match self.with_connection(&name, list_tools) {
                    Ok(mut listed) => {
                        listed.retain(|tool| matches(tool, &words));
                        if words.is_empty() && listed.len() > MAX_SCHEMAS {
                            listed.iter_mut().for_each(|tool| tool.input_schema = None);
                        } else {
                            listed.truncate(MAX_SCHEMAS);
                        }
                        tools = Some(listed);
                    }
                    Err(message) => failure = Some(message),
                }
            }
            let mut entry = self.describe(&name, self.check(&name)?);
            entry.tools = tools;
            if failure.is_some() {
                entry.problem = failure;
            }
            found.push(entry);
        }
        Ok(found)
    }
}

#[cfg(test)]
#[path = "../tests/unit/mcp_hub_tests.rs"]
mod tests;
