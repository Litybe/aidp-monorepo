//! The MCP hub of one session: which upstream servers are active, started on first use.

use crate::mcp_hub_session::McpHubSession;
use crate::mcp_upstream::McpConnector;
use crate::models::constants::mcp_hub::*;
use crate::models::constants::mcp_servers::UNKNOWN_SERVER;
use crate::models::enums::mcp_hub_state::McpHubState;
use crate::models::enums::mcp_upstream_error::McpUpstreamError;
use crate::models::mcp_call_params::McpCallParams;
use crate::models::mcp_client_info::McpClientInfo;
use crate::models::mcp_cursor_params::McpCursorParams;
use crate::models::mcp_hub_connection::McpHubConnection;
use crate::models::mcp_hub_definition::McpHubDefinition;
use crate::models::mcp_hub_grants::McpHubGrants;
use crate::models::mcp_hub_server::McpHubServer;
use crate::models::mcp_hub_tool::McpHubTool;
use crate::models::mcp_initialize_params::McpInitializeParams;
use crate::models::mcp_tools_page::McpToolsPage;
use aidp_agents::models::constants::json_rpc::METHOD_INITIALIZE;
use aidp_agents::models::constants::json_rpc::METHOD_TOOLS_CALL;
use aidp_agents::models::constants::json_rpc::METHOD_TOOLS_LIST;
use aidp_gateway_sessions::mcp_hub_store::{server_denied, tool_denied};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub struct McpHub<'a> {
    definitions: BTreeMap<String, McpHubDefinition>,
    session: &'a dyn McpHubSession,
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
    let mut seen = BTreeSet::new();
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
        if cursor
            .as_ref()
            .is_none_or(|next| !seen.insert(next.clone()))
        {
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
    pub fn new(
        definitions: BTreeMap<String, McpHubDefinition>,
        session: &'a dyn McpHubSession,
        connector: &'a dyn McpConnector,
    ) -> Self {
        Self {
            definitions,
            session,
            open: BTreeMap::new(),
            connector,
        }
    }

    /// The current grants; a server no longer usable is stopped.
    fn grants(&mut self) -> Result<McpHubGrants, String> {
        let grants = self.session.grants()?;
        if grants.hub_disabled {
            self.open.clear();
            return Err(HUB_DISABLED.to_string());
        }
        self.open.retain(|name, _| {
            grants.active.contains(name) && !server_denied(&grants.denied_tools, name)
        });
        Ok(grants)
    }

    fn check(&self, server: &str) -> Result<&McpHubDefinition, String> {
        self.definitions
            .get(server)
            .ok_or_else(|| format!("{UNKNOWN_SERVER}: {server}"))
    }

    fn describe(
        &self,
        name: &str,
        definition: &McpHubDefinition,
        grants: &McpHubGrants,
    ) -> McpHubServer {
        let state = if server_denied(&grants.denied_tools, name) {
            McpHubState::Denied
        } else if !grants.active.contains(name) {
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
            omitted_tools: None,
        }
    }

    pub fn enable(&mut self, server: &str) -> Result<McpHubServer, String> {
        self.check(server)?;
        if server_denied(&self.grants()?.denied_tools, server) {
            return Err(format!("{DENIED_SERVER}: {server}"));
        }
        self.session.enable(server)?;
        let grants = self.grants()?;
        Ok(self.describe(server, self.check(server)?, &grants))
    }

    /// Runs `action` on the started connection of an active server; a broken one is dropped.
    fn with_connection<T>(
        &mut self,
        server: &str,
        grants: &McpHubGrants,
        action: impl FnOnce(&mut McpHubConnection) -> Result<T, McpUpstreamError>,
    ) -> Result<T, String> {
        let held = self.open.remove(server);
        let definition = self.check(server)?;
        if server_denied(&grants.denied_tools, server) {
            return Err(format!("{DENIED_SERVER}: {server}"));
        }
        if !grants.active.contains(server) {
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
        let grants = self.grants()?;
        if tool_denied(&grants.denied_tools, server, tool) {
            return Err(format!("{DENIED_TOOL}: {server}/{tool}"));
        }
        self.with_connection(server, &grants, |connection| {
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
        let grants = self.grants()?;
        let mut found = Vec::new();
        for name in names {
            let mut tools = None;
            let mut failure = None;
            let mut omitted_tools = None;
            let wanted = server.is_some() || !words.is_empty();
            let usable =
                grants.active.contains(&name) && !server_denied(&grants.denied_tools, &name);
            if wanted && usable {
                match self.with_connection(&name, &grants, list_tools) {
                    Ok(mut listed) => {
                        listed.retain(|tool| {
                            matches(tool, &words)
                                && !tool_denied(&grants.denied_tools, &name, &tool.name)
                        });
                        if words.is_empty() && listed.len() > MAX_SCHEMAS {
                            listed.iter_mut().for_each(|tool| tool.input_schema = None);
                        } else {
                            omitted_tools = listed
                                .len()
                                .checked_sub(MAX_SCHEMAS)
                                .filter(|omitted| *omitted > 0);
                            listed.truncate(MAX_SCHEMAS);
                        }
                        tools = Some(listed);
                    }
                    Err(message) => failure = Some(message),
                }
            }
            let mut entry = self.describe(&name, self.check(&name)?, &grants);
            entry.tools = tools;
            entry.omitted_tools = omitted_tools;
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
