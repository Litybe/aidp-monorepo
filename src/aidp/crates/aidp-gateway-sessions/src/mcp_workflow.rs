//! The MCP servers a flow or a pipeline switches on: built-in rules, its `mcp:`, the user's list.

use crate::mcp_hub_store::McpHubStore;
use crate::models::constants::mcp_hub::*;
use aidp_gateway_base::models::enums::mcp_workflow_kind::McpWorkflowKind;
use aidp_gateway_base::models::workflow_mcp::WorkflowMcp;
use aidp_util::names::{PROJECT_FLOW_DIR, TEMPLATES_DIR};
use std::collections::BTreeSet;
use std::path::Path;

fn owned<'a>(servers: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    servers.into_iter().map(str::to_string).collect()
}

/// The kind of work is read from the id (`game-art-goal`, `audio-produce-goal`).
pub fn rules(id: &str, project_checkout: bool) -> BTreeSet<String> {
    let mut servers = BTreeSet::new();
    for segment in id.split(ID_SEPARATOR) {
        match segment {
            ART_KIND => servers.extend(owned(ART_SERVERS)),
            AUDIO_KIND => servers.extend(owned(AUDIO_SERVERS)),
            _ => {}
        }
    }
    if project_checkout {
        servers.insert(UNITY_SERVER.to_string());
    }
    servers
}

/// The `mcp:` of the pipeline `template`, the ones of the pipelines it composes included.
pub fn declared_by_pipeline(
    skill_root: Option<&Path>,
    cwd: Option<&Path>,
    template: &str,
) -> BTreeSet<String> {
    let directories: Vec<_> = [
        skill_root.map(|root| root.join(TEMPLATES_DIR)),
        cwd.map(|cwd| cwd.join(PROJECT_FLOW_DIR)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let roots: Vec<&Path> = directories.iter().map(|path| path.as_path()).collect();
    let path = match aidp_core::compose::resolve_ref(template, &roots) {
        Ok(path) => path,
        Err(error) => {
            tracing::debug!("`mcp:` of pipeline `{template}` not read: {error:#}");
            return BTreeSet::new();
        }
    };
    let declared = aidp_core::pipeline::load(&path)
        .and_then(|pipeline| aidp_core::compose::expand(&pipeline, &roots));
    match declared {
        Ok(pipeline) => pipeline.mcp.into_iter().collect(),
        Err(error) => {
            tracing::warn!("`mcp:` of pipeline `{template}` not read: {error:#}");
            BTreeSet::new()
        }
    }
}

/// The user's list of a pipeline, else its rules and its `mcp:`.
pub fn pipeline_servers(
    store: &McpHubStore,
    skill_root: Option<&Path>,
    cwd: Option<&Path>,
    template: &str,
) -> BTreeSet<String> {
    store
        .workflow_override(McpWorkflowKind::Pipeline, template)
        .unwrap_or_else(|| {
            let mut servers = rules(template, false);
            servers.extend(declared_by_pipeline(skill_root, cwd, template));
            servers
        })
}

/// What the flow `id` gives every session it launches.
pub fn flow_servers(
    store: &McpHubStore,
    id: &str,
    project_checkout: bool,
    declared: &[String],
) -> WorkflowMcp {
    match store.workflow_override(McpWorkflowKind::Flow, id) {
        Some(servers) => WorkflowMcp {
            servers,
            overridden: true,
        },
        None => {
            let mut servers = rules(id, project_checkout);
            servers.extend(declared.iter().cloned());
            WorkflowMcp {
                servers,
                overridden: false,
            }
        }
    }
}

/// What a new session of `template`, launched by `flow` or not, switches on.
pub fn session_servers(
    store: &McpHubStore,
    skill_root: Option<&Path>,
    cwd: &Path,
    template: Option<&str>,
    flow: Option<&WorkflowMcp>,
) -> BTreeSet<String> {
    let mut servers = flow.map(|flow| flow.servers.clone()).unwrap_or_default();
    if let Some(template) = template.filter(|_| !flow.is_some_and(|flow| flow.overridden)) {
        servers.extend(pipeline_servers(store, skill_root, Some(cwd), template));
    }
    servers
}

#[cfg(test)]
#[path = "../tests/unit/mcp_workflow_tests.rs"]
mod tests;
