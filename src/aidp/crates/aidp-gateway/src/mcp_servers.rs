use crate::mcp_entry;
use crate::models::constants::agent_tools::KEY_ENABLED;
use crate::models::constants::mcp_servers::*;
use crate::models::enums::mcp_server_source::McpServerSource;
use crate::models::mcp_server_invalid::McpServerInvalid;
use crate::models::mcp_server_summary::McpServerSummary;
use crate::models::mcp_server_upsert_request::McpServerUpsertRequest;
use aidp_agents::models::constants::mcp::ARGS_KEY;
use aidp_agents::models::constants::mcp::COMMAND_KEY;
use aidp_agents::models::constants::mcp::ENV_KEY;
use aidp_agents::models::constants::mcp::HEADERS_KEY;
use aidp_agents::models::constants::mcp::SERVERS_KEY;
use aidp_agents::models::constants::mcp::SERVER_URL_KEY as KEY_SERVER_URL;
use aidp_agents::models::constants::mcp::TYPE_KEY;
use aidp_agents::models::constants::mcp::URL_KEY;
use aidp_agents::models::constants::mcp::{HTTPS_SCHEME, HTTP_SCHEME};
use aidp_agents::{models::mcp_configuration::McpConfiguration, McpServerConfig, McpTransport};
use aidp_gateway_sessions::models::mcp_configuration_registry::McpConfigurationRegistry;
use aidp_util::sync::lock;
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;

fn read_document(root: &Path) -> anyhow::Result<Map<String, Value>> {
    match std::fs::read_to_string(root.join(MCP_FILE)) {
        Ok(text) => match serde_json::from_str::<Value>(&text)? {
            Value::Object(document) => Ok(document),
            _ => Err(McpServerInvalid(".mcp.json is not a JSON object").into()),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(error) => Err(error.into()),
    }
}

fn write_document(root: &Path, document: Map<String, Value>) -> anyhow::Result<()> {
    let text = serde_json::to_string_pretty(&Value::Object(document))?;
    Ok(aidp_util::fs::write_atomic(
        &root.join(MCP_FILE),
        text.as_bytes(),
    )?)
}

/// The `mcpServers` of `document`, added when absent or null; any other value is refused, never replaced.
fn servers_of(
    document: &mut Map<String, Value>,
) -> Result<&mut Map<String, Value>, McpServerInvalid> {
    let entry = document.entry(SERVERS_KEY).or_insert(Value::Null);
    if entry.is_null() {
        *entry = Value::Object(Map::new());
    }
    entry
        .as_object_mut()
        .ok_or(McpServerInvalid(SERVERS_NOT_OBJECT))
}

fn string_map(value: Option<&Value>) -> BTreeMap<String, String> {
    value
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn text_of(entry: &Value, key: &str) -> Option<String> {
    entry.get(key).and_then(Value::as_str).map(str::to_string)
}

fn url_of(entry: &Value) -> Option<String> {
    mcp_entry::url(entry)
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// [`mcp_entry::transport`], except that a `command` under a `type` not known as HTTP stays stdio here.
fn transport_of(entry: &Value) -> McpTransport {
    let http_kinds = [TYPE_HTTP, TYPE_SSE, TYPE_STREAMABLE_HTTP];
    let other_kind = entry
        .get(TYPE_KEY)
        .and_then(Value::as_str)
        .is_some_and(|kind| !http_kinds.contains(&kind));
    if other_kind && entry.get(COMMAND_KEY).is_some() {
        McpTransport::Stdio
    } else {
        mcp_entry::transport(entry)
    }
}

fn summary_of(name: &str, entry: &Value, source: McpServerSource) -> McpServerSummary {
    McpServerSummary {
        name: name.to_string(),
        transport: transport_of(entry),
        command: text_of(entry, COMMAND_KEY),
        args: entry
            .get(ARGS_KEY)
            .and_then(Value::as_array)
            .map(|args| {
                args.iter()
                    .filter_map(|arg| arg.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
        url: url_of(entry),
        env_keys: string_map(entry.get(ENV_KEY)).into_keys().collect(),
        header_keys: string_map(entry.get(HEADERS_KEY)).into_keys().collect(),
        enabled: !mcp_entry::is_off(entry),
        source,
    }
}

fn valid_name(name: &str) -> bool {
    aidp_util::identifier::is_path_segment(name)
        && name
            .chars()
            .all(aidp_util::identifier::is_identifier_character)
}

fn merged_secrets(
    requested: Option<&BTreeMap<String, String>>,
    stored: &Value,
    key: &str,
) -> Option<Value> {
    let requested = requested?;
    let existing = string_map(stored.get(key));
    let merged: Map<String, Value> = requested
        .iter()
        .map(|(name, value)| {
            let kept = if value.is_empty() {
                existing.get(name).cloned().unwrap_or_default()
            } else {
                value.clone()
            };
            (name.clone(), Value::String(kept))
        })
        .collect();
    Some(Value::Object(merged))
}

/// Servers declared in the `.mcp.json` of `root`, then runtime-only ones from the registry.
pub fn list_servers(
    root: &Path,
    source: McpServerSource,
    registry: &McpConfigurationRegistry,
) -> anyhow::Result<Vec<McpServerSummary>> {
    let mut document = read_document(root)?;
    let mut summaries: Vec<McpServerSummary> = servers_of(&mut document)?
        .iter()
        .map(|(name, entry)| summary_of(name, entry, source))
        .collect();
    let runtime = lock(&registry.configurations);
    for configuration in runtime.values() {
        for server in &configuration.servers {
            if summaries.iter().all(|known| known.name != server.name) {
                summaries.push(McpServerSummary {
                    name: server.name.clone(),
                    transport: server.transport,
                    command: server.command.clone(),
                    args: server.args.clone(),
                    url: server.url.clone(),
                    env_keys: server.env.keys().cloned().collect(),
                    header_keys: server.headers.keys().cloned().collect(),
                    enabled: true,
                    source: McpServerSource::Runtime,
                });
            }
        }
    }
    Ok(summaries)
}

/// Creates or updates one server in `.mcp.json`, keeping unchanged secret values and unknown fields.
pub fn upsert_server(
    root: &Path,
    name: &str,
    request: McpServerUpsertRequest,
    source: McpServerSource,
) -> anyhow::Result<McpServerSummary> {
    if !valid_name(name) {
        return Err(McpServerInvalid(INVALID_NAME).into());
    }
    let mut document = read_document(root)?;
    let servers = servers_of(&mut document)?;
    let stored = servers.get(name).cloned().unwrap_or_else(|| json!({}));
    let transport = request
        .transport
        .or_else(|| {
            servers
                .contains_key(name)
                .then(|| summary_of(name, &stored, source).transport)
        })
        .ok_or(McpServerInvalid(MISSING_TRANSPORT))?;
    let mut entry = stored.as_object().cloned().unwrap_or_default();
    match transport {
        McpTransport::Stdio => {
            let command = request.command.or_else(|| text_of(&stored, COMMAND_KEY));
            let command = command.filter(|command| !command.trim().is_empty());
            entry.insert(
                COMMAND_KEY.to_string(),
                Value::String(command.ok_or(McpServerInvalid(STDIO_NEEDS_COMMAND))?),
            );
            entry.remove(URL_KEY);
            entry.remove(KEY_SERVER_URL);
            entry.remove(HEADERS_KEY);
            entry.remove(TYPE_KEY);
            if let Some(args) = request.args {
                entry.insert(ARGS_KEY.to_string(), json!(args));
            }
            if let Some(env) = merged_secrets(request.env.as_ref(), &stored, ENV_KEY) {
                entry.insert(ENV_KEY.to_string(), env);
            }
        }
        McpTransport::Http => {
            let url = request.url.or_else(|| url_of(&stored));
            let url =
                url.filter(|url| url.starts_with(HTTP_SCHEME) || url.starts_with(HTTPS_SCHEME));
            entry.insert(
                URL_KEY.to_string(),
                Value::String(url.ok_or(McpServerInvalid(HTTP_NEEDS_URL))?),
            );
            entry.remove(KEY_SERVER_URL);
            let kind = text_of(&stored, TYPE_KEY)
                .filter(|kind| kind == TYPE_SSE || kind == TYPE_STREAMABLE_HTTP)
                .unwrap_or_else(|| TYPE_HTTP.to_string());
            entry.insert(TYPE_KEY.to_string(), Value::String(kind));
            for key in [COMMAND_KEY, ARGS_KEY, ENV_KEY] {
                entry.remove(key);
            }
            if let Some(headers) = merged_secrets(request.headers.as_ref(), &stored, HEADERS_KEY) {
                entry.insert(HEADERS_KEY.to_string(), headers);
            }
        }
    }
    if let Some(enabled) = request.enabled {
        if enabled {
            entry.remove(KEY_DISABLED);
            if entry.get(KEY_ENABLED) == Some(&Value::Bool(false)) {
                entry.remove(KEY_ENABLED);
            }
        } else {
            entry.insert(KEY_DISABLED.to_string(), Value::Bool(true));
        }
    }
    let entry = Value::Object(entry);
    let summary = summary_of(name, &entry, source);
    servers.insert(name.to_string(), entry);
    write_document(root, document)?;
    Ok(summary)
}

/// Removes one server from `.mcp.json`; false when it was not declared there.
pub fn delete_server(root: &Path, name: &str) -> anyhow::Result<bool> {
    let mut document = read_document(root)?;
    let removed = servers_of(&mut document)?.remove(name).is_some();
    if removed {
        write_document(root, document)?;
    }
    Ok(removed)
}

/// The texts of `server` that may name a `${NAME}` variable.
fn expandable(server: &McpServerConfig) -> impl Iterator<Item = &String> {
    server
        .url
        .iter()
        .chain(&server.command)
        .chain(&server.args)
        .chain(server.headers.values())
        .chain(server.env.values())
}

/// Replaces the registry entry of one scope with the enabled servers of its `.mcp.json`.
/// `${NAME}` values come from the daemon's environment; a server that stays invalid is left out.
pub fn sync_registry(
    registry: &McpConfigurationRegistry,
    scope: &str,
    root: &Path,
) -> anyhow::Result<()> {
    let mut document = read_document(root)?;
    let declared: Vec<McpServerConfig> = servers_of(&mut document)?
        .iter()
        .filter(|(_, entry)| !mcp_entry::is_off(entry))
        .map(|(name, entry)| {
            let summary = summary_of(name, entry, McpServerSource::Runtime);
            McpServerConfig {
                name: name.clone(),
                transport: summary.transport,
                url: summary.url,
                headers: string_map(entry.get(HEADERS_KEY)),
                command: summary.command,
                args: summary.args,
                env: string_map(entry.get(ENV_KEY)),
            }
        })
        .collect();
    let referenced = RefCell::new(BTreeMap::new());
    let lookup = |name: &str| {
        let value = std::env::var(name).ok().filter(|value| !value.is_empty())?;
        referenced
            .borrow_mut()
            .insert(name.to_string(), value.clone());
        Some(value)
    };
    for text in declared.iter().flat_map(expandable) {
        let _ = aidp_util::env::expand(text, &lookup);
    }
    let environment = referenced.into_inner();
    let (servers, refused): (Vec<_>, Vec<_>) = declared.into_iter().partition(|server| {
        McpConfiguration {
            servers: vec![server.clone()],
            environment: environment.clone(),
        }
        .validate()
        .is_ok()
    });
    for server in refused {
        tracing::warn!(server = %server.name, "MCP server left out of the registry: invalid, or a variable it names is not set");
    }
    registry.upsert(
        format!("{REGISTRY_ID_PREFIX}{scope}"),
        McpConfiguration {
            servers,
            environment,
        },
    )
}

#[cfg(test)]
#[path = "../tests/unit/mcp_servers_tests.rs"]
mod tests;
