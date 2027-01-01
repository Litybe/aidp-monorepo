//! The hub catalog of the daemon with the switches of the defaults or of a session, and their changes.

use crate::agent_tools::AgentToolsSources;
use crate::models::constants::mcp_hub::DENIED_SERVER;
use crate::models::constants::mcp_servers::UNKNOWN_SERVER;
use crate::models::mcp_catalog_server::McpCatalogServer;
use crate::models::mcp_hub_definition::McpHubDefinition;
use crate::models::mcp_hub_view::McpHubView;
use aidp_agents::McpServerConfig;
use aidp_core::domain_error::DomainError;
use aidp_gateway_sessions::mcp_hub_store::{server_denied, McpHubStore};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The servers of this machine, plus the project ones of a session working in `cwd`.
pub fn definitions(cwd: Option<&Path>) -> BTreeMap<String, McpHubDefinition> {
    let home = aidp_util::paths::home_dir();
    let local = crate::slash_commands::local_app_data();
    let project = cwd.map(|cwd| AgentToolsSources {
        cwd,
        boundary: None,
        home: home.as_deref(),
        local_app_data: None,
        registered_servers: Vec::new(),
        variable_defined: &|_| true,
    });
    crate::mcp_hub_config::load(
        home.as_deref(),
        local.as_deref(),
        project.as_ref(),
        &|name| std::env::var(name).ok().filter(|value| !value.is_empty()),
    )
}

/// The servers of `definitions` a session working in `cwd` can plug in directly.
pub fn usable(cwd: &Path) -> BTreeMap<String, McpServerConfig> {
    definitions(Some(cwd))
        .into_iter()
        .filter(|(_, definition)| definition.problem.is_none())
        .map(|(name, definition)| (name, definition.config))
        .collect()
}

fn view(
    definitions: &BTreeMap<String, McpHubDefinition>,
    active: &BTreeSet<String>,
    denied_tools: BTreeMap<String, Vec<String>>,
    hub: bool,
) -> McpHubView {
    let servers = definitions
        .iter()
        .map(|(name, definition)| {
            let denied = server_denied(&denied_tools, name);
            McpCatalogServer {
                name: name.clone(),
                transport: definition.config.transport,
                active: !denied && active.contains(name),
                denied,
            }
        })
        .collect();
    McpHubView {
        servers,
        denied_tools,
        hub,
    }
}

pub(crate) fn check_known(
    definitions: &BTreeMap<String, McpHubDefinition>,
    server: &str,
) -> Result<(), DomainError> {
    if definitions.contains_key(server) {
        Ok(())
    } else {
        Err(DomainError::NotFound(format!("{UNKNOWN_SERVER}: {server}")))
    }
}

fn check_allowed(
    store: &McpHubStore,
    session: &str,
    definitions: &BTreeMap<String, McpHubDefinition>,
    server: &str,
) -> Result<(), DomainError> {
    check_known(definitions, server)?;
    if server_denied(&store.session(session).denied_tools, server) {
        return Err(DomainError::Conflict(format!("{DENIED_SERVER}: {server}")));
    }
    Ok(())
}

pub fn defaults(
    store: &McpHubStore,
    definitions: &BTreeMap<String, McpHubDefinition>,
) -> McpHubView {
    view(definitions, &store.defaults(), BTreeMap::new(), false)
}

pub fn set_defaults(
    store: &McpHubStore,
    definitions: &BTreeMap<String, McpHubDefinition>,
    enabled: BTreeSet<String>,
) -> anyhow::Result<McpHubView> {
    for server in &enabled {
        check_known(definitions, server)?;
    }
    store.set_defaults(enabled)?;
    Ok(defaults(store, definitions))
}

pub fn session(
    store: &McpHubStore,
    session: &str,
    definitions: &BTreeMap<String, McpHubDefinition>,
) -> McpHubView {
    let choice = store.session(session);
    view(
        definitions,
        &choice.enabled.unwrap_or_default(),
        choice.denied_tools,
        choice.hub,
    )
}

/// Replaces the active servers of `id`; a forbidden one refuses the whole list.
pub fn set_session(
    store: &McpHubStore,
    id: &str,
    definitions: &BTreeMap<String, McpHubDefinition>,
    enabled: BTreeSet<String>,
) -> anyhow::Result<McpHubView> {
    for server in &enabled {
        check_allowed(store, id, definitions, server)?;
    }
    store.set_enabled(id, enabled)?;
    Ok(session(store, id, definitions))
}

pub fn enable(
    store: &McpHubStore,
    id: &str,
    definitions: &BTreeMap<String, McpHubDefinition>,
    server: &str,
) -> anyhow::Result<McpHubView> {
    check_allowed(store, id, definitions, server)?;
    store.enable(id, server)?;
    Ok(session(store, id, definitions))
}

#[cfg(test)]
#[path = "../tests/unit/mcp_hub_catalog_tests.rs"]
mod tests;
