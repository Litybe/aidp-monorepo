//! Upstream MCP definitions of the user's Hermes and Claude Code configs. Values never leave the process.

use crate::agent_tools::{approved_claude_servers, read_yaml, AgentToolsSources};
use crate::mcp_entry;
use crate::models::constants::agent_tools::HERMES_ENV_FILE;
use crate::models::constants::mcp_hub::{INCOMPLETE_DEFINITION, MISSING_VARIABLE};
use crate::models::constants::slash_commands::KEY_MCP_SERVERS_YAML;
use crate::models::mcp_hub_definition::McpHubDefinition;
use crate::slash_commands::{read_config, read_json};
use aidp_agents::config::CLAUDE_HOME_JSON;
use aidp_agents::models::constants::mcp::ARGS_KEY;
use aidp_agents::models::constants::mcp::COMMAND_KEY;
use aidp_agents::models::constants::mcp::ENV_KEY;
use aidp_agents::models::constants::mcp::HEADERS_KEY;
use aidp_agents::models::constants::mcp::HUB_SERVER_NAME as HUB_SERVER;
use aidp_agents::models::constants::mcp::SERVERS_KEY;
use aidp_agents::{McpServerConfig, McpTransport, ProviderRunner};
use aidp_gateway_sessions::builtin_providers::layout_of;
use aidp_gateway_sessions::models::constants::mcp_hub::SUBCOMMAND_ARGS as HUB_ARGS;
use aidp_util::env;
use aidp_util::names::HERMES_APP_DIR as HERMES_DIR;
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
        if !mcp_entry::is_off(entry) && (name == HUB_SERVER || !is_hub(entry)) {
            definitions
                .entry(name.to_string())
                .or_insert_with(|| definition(name, entry, &lookup));
        }
    };
    let hermes = layout_of(ProviderRunner::Hermes)
        .mcp_config
        .and_then(|file| file.resolve(None, local_app_data))
        .and_then(|file| read_yaml(&file));
    for (name, entry) in servers(hermes.as_ref(), KEY_MCP_SERVERS_YAML) {
        add(name, entry);
    }
    for (name, entry) in project.map(approved_claude_servers).unwrap_or_default() {
        add(&name, &entry);
    }
    let user = home.and_then(|home| read_json(&home.join(CLAUDE_HOME_JSON)));
    for (name, entry) in servers(user.as_ref(), SERVERS_KEY) {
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
    let args = entry.get(ARGS_KEY).and_then(Value::as_array);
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
    let url = mcp_entry::url(entry).and_then(&mut text);
    let command = entry.get(COMMAND_KEY).and_then(&mut text);
    let args = entry
        .get(ARGS_KEY)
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
    let (headers, env) = (map(HEADERS_KEY), map(ENV_KEY));
    let transport = mcp_entry::transport(entry);
    let complete = if transport == McpTransport::Http {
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
            transport,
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
