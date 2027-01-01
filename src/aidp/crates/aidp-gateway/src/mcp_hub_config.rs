//! Upstream MCP definitions of the user's Hermes and Claude Code configs. Values never leave the process.

use crate::agent_tools::{approved_claude_servers, is_off, read_yaml, AgentToolsSources};
use crate::models::constants::agent_tools::{HERMES_ENV_FILE, KEY_SERVER_URL};
use crate::models::constants::hermes_home::HERMES_DIR;
use crate::models::constants::mcp_hub::{
    HUB_ARGS, HUB_SERVER, INCOMPLETE_DEFINITION, MISSING_VARIABLE, STDIO_TYPE,
};
use crate::models::constants::mcp_servers::{
    KEY_ARGS, KEY_COMMAND, KEY_ENV, KEY_HEADERS, KEY_TYPE, KEY_URL,
};
use crate::models::constants::slash_commands::{
    CLAUDE_JSON_FILE, HERMES_CONFIG_FILE, KEY_MCP_SERVERS, KEY_MCP_SERVERS_YAML,
};
use crate::models::mcp_hub_definition::McpHubDefinition;
use crate::slash_commands::{read_config, read_json};
use aidp_agents::{McpServerConfig, McpTransport};
use aidp_util::env;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// Hermes entries first, then the approved Claude ones of `project`, then the Claude user ones:
/// the first definition of a name wins.
pub fn load(
    home: Option<&Path>,
    local_app_data: Option<&Path>,
    project: Option<&AgentToolsSources>,
    variable: &dyn Fn(&str) -> Option<String>,
) -> BTreeMap<String, McpHubDefinition> {
    let hermes = local_app_data.map(|local| local.join(HERMES_DIR));
    let dotenv = hermes
        .as_ref()
        .and_then(|directory| read_config(&directory.join(HERMES_ENV_FILE)))
        .map(|text| env::parse_dotenv(&text))
        .unwrap_or_default();
    let lookup = |name: &str| variable(name).or_else(|| dotenv.get(name).cloned());
    let mut definitions = BTreeMap::new();
    let mut add = |name: &str, entry: &Value| {
        if !is_off(entry) && (name == HUB_SERVER || !is_hub(entry)) {
            definitions
                .entry(name.to_string())
                .or_insert_with(|| definition(name, entry, &lookup));
        }
    };
    let hermes = hermes.and_then(|directory| read_yaml(&directory.join(HERMES_CONFIG_FILE)));
    for (name, entry) in servers(hermes.as_ref(), KEY_MCP_SERVERS_YAML) {
        add(name, entry);
    }
    for (name, entry) in project.map(approved_claude_servers).unwrap_or_default() {
        add(&name, &entry);
    }
    let user = home.and_then(|home| read_json(&home.join(CLAUDE_JSON_FILE)));
    for (name, entry) in servers(user.as_ref(), KEY_MCP_SERVERS) {
        add(name, entry);
    }
    definitions
}

fn servers<'a>(
    document: Option<&'a Value>,
    key: &str,
) -> impl Iterator<Item = (&'a String, &'a Value)> {
    document
        .and_then(|document| document.get(key)?.as_object())
        .into_iter()
        .flatten()
}

fn is_hub(entry: &Value) -> bool {
    let args = entry.get(KEY_ARGS).and_then(Value::as_array);
    args.is_some_and(|args| {
        args.windows(HUB_ARGS.len())
            .any(|pair| pair.iter().zip(HUB_ARGS).all(|(arg, hub)| arg == hub))
    })
}

fn definition(
    name: &str,
    entry: &Value,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> McpHubDefinition {
    let mut missing = Vec::new();
    let mut text = |value: &Value| {
        value.as_str().map(|text| {
            env::expand(text, lookup).unwrap_or_else(|names| {
                missing.extend(names);
                text.to_string()
            })
        })
    };
    let url = entry
        .get(KEY_URL)
        .or_else(|| entry.get(KEY_SERVER_URL))
        .and_then(&mut text);
    let command = entry.get(KEY_COMMAND).and_then(&mut text);
    let args = entry
        .get(KEY_ARGS)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(&mut text)
        .collect();
    let mut map = |key: &str| -> BTreeMap<String, String> {
        entry
            .get(key)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(name, value)| Some((name.clone(), text(value)?)))
            .collect()
    };
    let (headers, env) = (map(KEY_HEADERS), map(KEY_ENV));
    let http = match entry.get(KEY_TYPE).and_then(Value::as_str) {
        Some(kind) => kind != STDIO_TYPE,
        None => url.is_some(),
    };
    let complete = if http {
        url.is_some()
    } else {
        command.is_some()
    };
    let problem = if !missing.is_empty() {
        Some(format!("{MISSING_VARIABLE}: {}", missing.join(", ")))
    } else {
        (!complete).then(|| INCOMPLETE_DEFINITION.to_string())
    };
    McpHubDefinition {
        config: McpServerConfig {
            name: name.to_string(),
            transport: if http {
                McpTransport::Http
            } else {
                McpTransport::Stdio
            },
            url,
            headers,
            command,
            args,
            env,
        },
        problem,
    }
}

#[cfg(test)]
#[path = "../tests/unit/mcp_hub_config_tests.rs"]
mod tests;
