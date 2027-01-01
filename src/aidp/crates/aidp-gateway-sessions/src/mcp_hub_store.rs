//! Which MCP servers the hub serves: the daemon defaults and the choice of each session.

use crate::models::constants::mcp_hub::STORE_FILE;
use crate::models::mcp_hub_document::McpHubDocument;
use crate::models::mcp_session_choice::McpSessionChoice;
use aidp_agents::models::agent_spec::denies_whole_server;
use aidp_agents::models::constants::mcp::HUB_SERVER_NAME as SERVER_NAME;
use aidp_agents::models::constants::mcp::RAG_SERVER_NAME;
use aidp_gateway_base::json_store::JsonStore;
use aidp_gateway_base::models::enums::mcp_workflow_kind::McpWorkflowKind;
use aidp_gateway_base::store::{document_error_of, UnreadableDocument};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Server names compare without case, `_` standing for `-`.
fn key(server: &str) -> String {
    server.to_ascii_lowercase().replace('_', "-")
}

fn rules<'a>(
    denied: &'a BTreeMap<String, Vec<String>>,
    server: &str,
) -> impl Iterator<Item = &'a Vec<String>> {
    let wanted = key(server);
    denied
        .iter()
        .filter(move |(name, _)| key(name) == wanted)
        .map(|(_, tools)| tools)
}

/// A server is forbidden whole by an empty list or `*`.
pub fn server_denied(denied: &BTreeMap<String, Vec<String>>, server: &str) -> bool {
    rules(denied, server).any(|tools| denies_whole_server(tools))
}

pub fn tool_denied(denied: &BTreeMap<String, Vec<String>>, server: &str, tool: &str) -> bool {
    server_denied(denied, server)
        || rules(denied, server).any(|tools| tools.iter().any(|name| name == tool))
}

/// True when anything of the server is forbidden, one tool included.
pub fn server_restricted(denied: &BTreeMap<String, Vec<String>>, server: &str) -> bool {
    rules(denied, server).next().is_some()
}

/// The unreadable-document report of the hub choices under `state_dir`, when it is one.
pub fn document_error(state_dir: &Path) -> Option<UnreadableDocument> {
    document_error_of::<McpHubDocument>(state_dir, STORE_FILE)
}

pub struct McpHubStore {
    document: JsonStore<McpHubDocument>,
}

fn defaults_of(document: &McpHubDocument) -> BTreeSet<String> {
    document
        .defaults
        .clone()
        .unwrap_or_else(|| BTreeSet::from([SERVER_NAME, RAG_SERVER_NAME].map(str::to_string)))
}

/// Adds the hub to the lists saved before it could be switched off.
fn list_hub(document: &mut McpHubDocument) {
    if std::mem::replace(&mut document.hub_listed, true) {
        return;
    }
    let sessions = document.sessions.values_mut();
    let lists = sessions.filter_map(|choice| choice.enabled.as_mut());
    for list in lists.chain(document.defaults.as_mut()) {
        list.insert(SERVER_NAME.to_string());
    }
}

impl McpHubStore {
    pub fn new(state_dir: &Path) -> Self {
        Self {
            document: JsonStore::new(state_dir.join(STORE_FILE)),
        }
    }

    fn read(&self) -> McpHubDocument {
        let mut document = self.document.read();
        list_hub(&mut document);
        document
    }

    fn update(&self, change: impl FnOnce(&mut McpHubDocument)) -> anyhow::Result<()> {
        self.document.update(|document| {
            list_hub(document);
            change(document);
        })
    }

    pub fn defaults(&self) -> BTreeSet<String> {
        defaults_of(&self.read())
    }

    pub fn set_defaults(&self, enabled: BTreeSet<String>) -> anyhow::Result<()> {
        self.update(|document| document.defaults = Some(enabled))
    }

    pub fn workflow_override(&self, kind: McpWorkflowKind, id: &str) -> Option<BTreeSet<String>> {
        self.read().workflows.get(&kind)?.get(id).cloned()
    }

    /// `None` gives the workflow back its rules and its `mcp:`.
    pub fn set_workflow_override(
        &self,
        kind: McpWorkflowKind,
        id: &str,
        enabled: Option<BTreeSet<String>>,
    ) -> anyhow::Result<()> {
        self.update(|document| {
            let chosen = document.workflows.entry(kind).or_default();
            match enabled {
                Some(enabled) => chosen.insert(id.to_string(), enabled),
                None => chosen.remove(id),
            };
        })
    }

    /// The choice of `session`, the defaults filled in when it never changed them.
    pub fn session(&self, session: &str) -> McpSessionChoice {
        let document = self.read();
        let mut choice = document.sessions.get(session).cloned().unwrap_or_default();
        choice.enabled.get_or_insert_with(|| defaults_of(&document));
        choice
    }

    pub fn set_enabled(&self, session: &str, enabled: BTreeSet<String>) -> anyhow::Result<()> {
        self.update(|document| {
            let choice = document.sessions.entry(session.to_string()).or_default();
            choice.enabled = Some(enabled);
        })
    }

    /// Drops the choice of a deleted or never-launched session.
    pub fn forget(&self, session: &str) -> anyhow::Result<()> {
        if !self.read().sessions.contains_key(session) {
            return Ok(());
        }
        self.update(|document| {
            document.sessions.remove(session);
        })
    }

    /// Records that AIDP picks the servers of `session`, so that its switches mean something.
    pub fn mark_hub(&self, session: &str) -> anyhow::Result<()> {
        self.update(|document| {
            document
                .sessions
                .entry(session.to_string())
                .or_default()
                .hub = true;
        })
    }

    pub fn enable(&self, session: &str, server: &str) -> anyhow::Result<()> {
        self.update(|document| {
            let defaults = defaults_of(document);
            let choice = document.sessions.entry(session.to_string()).or_default();
            choice
                .enabled
                .get_or_insert(defaults)
                .insert(server.to_string());
        })
    }

    /// Records the launch of `session`: what it forbids is only ever added; a session continuing
    /// `parent` keeps its switches and its interdictions.
    pub fn open(
        &self,
        session: &str,
        parent: Option<&str>,
        denied: &BTreeMap<String, Vec<String>>,
        workflow: &BTreeSet<String>,
    ) -> anyhow::Result<()> {
        self.update(|document| {
            let inherited = parent.and_then(|id| document.sessions.get(id)).cloned();
            if inherited.is_none() && denied.is_empty() && workflow.is_empty() {
                return;
            }
            let inherited = inherited.unwrap_or_default();
            let defaults = defaults_of(document);
            let choice = document.sessions.entry(session.to_string()).or_default();
            if choice.enabled.is_none() {
                choice.enabled = inherited.enabled;
            }
            if choice.enabled.is_none() && !workflow.is_empty() {
                choice.enabled = Some(defaults.union(workflow).cloned().collect());
            }
            for (server, tools) in inherited.denied_tools.iter().chain(denied) {
                match choice.denied_tools.get_mut(server) {
                    None => {
                        choice.denied_tools.insert(server.clone(), tools.clone());
                    }
                    Some(held) if held.is_empty() => {}
                    Some(held) if tools.is_empty() => held.clear(),
                    Some(held) => {
                        for tool in tools {
                            if !held.contains(tool) {
                                held.push(tool.clone());
                            }
                        }
                    }
                }
            }
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/mcp_hub_store_tests.rs"]
mod tests;
