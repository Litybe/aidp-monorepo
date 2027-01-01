//! The table of the MCP servers of every flow and pipeline of the skill, and the user's changes.

use crate::models::constants::mcp_hub::{DENIED_SERVER, UNKNOWN_WORKFLOW};
use crate::models::mcp_hub_definition::McpHubDefinition;
use crate::models::mcp_workflow_row::McpWorkflowRow;
use crate::models::mcp_workflows_view::McpWorkflowsView;
use crate::models::pipeline_catalog::PipelineCatalog;
use aidp_core::domain_error::DomainError;
use aidp_core::models::enums::pipeline_kind::PipelineKind;
use aidp_flows::{models::enums::WorkspaceMode, StepKind};
use aidp_flows::{FlowDef, Step};
use aidp_gateway_base::models::enums::mcp_workflow_kind::McpWorkflowKind;
use aidp_gateway_sessions::mcp_hub_store::McpHubStore;
use aidp_gateway_sessions::mcp_workflow::{
    declared_by_pipeline, flow_servers, pipeline_servers, rules,
};
use aidp_gateway_sessions::models::constants::mcp_hub::UNITY_SERVER;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn pipelines_of<'a>(steps: &'a [Step], found: &mut BTreeSet<&'a str>) {
    for step in steps {
        if step.kind == StepKind::Pipeline {
            found.extend(step.use_.as_deref());
        }
        pipelines_of(&step.body, found);
    }
}

fn flow_row(store: &McpHubStore, skill_root: &Path, flow: &FlowDef) -> McpWorkflowRow {
    let project_checkout = flow.workspace == Some(WorkspaceMode::Project);
    let given = flow_servers(store, &flow.id, project_checkout, &flow.mcp);
    let mut effective = given.servers.clone();
    if !given.overridden {
        let mut templates = BTreeSet::new();
        pipelines_of(&flow.steps, &mut templates);
        for steps in flow.blocks.values() {
            pipelines_of(steps, &mut templates);
        }
        for template in templates {
            effective.extend(pipeline_servers(store, Some(skill_root), None, template));
        }
    }
    let denied: BTreeSet<String> = (!project_checkout)
        .then(|| UNITY_SERVER.to_string())
        .into_iter()
        .collect();
    effective.retain(|server| !denied.contains(server));
    McpWorkflowRow {
        kind: McpWorkflowKind::Flow,
        id: flow.id.clone(),
        rules: rules(&flow.id, project_checkout),
        declared: flow.mcp.iter().cloned().collect(),
        chosen: given.overridden.then_some(given.servers),
        effective,
        denied,
    }
}

fn pipeline_row(store: &McpHubStore, skill_root: &Path, id: &str) -> McpWorkflowRow {
    McpWorkflowRow {
        kind: McpWorkflowKind::Pipeline,
        id: id.to_string(),
        rules: rules(id, false),
        declared: declared_by_pipeline(Some(skill_root), None, id),
        chosen: store.workflow_override(McpWorkflowKind::Pipeline, id),
        effective: pipeline_servers(store, Some(skill_root), None, id),
        denied: BTreeSet::new(),
    }
}

pub fn list(store: &McpHubStore, skill_root: &Path) -> anyhow::Result<McpWorkflowsView> {
    let catalog = PipelineCatalog::new(skill_root.to_path_buf());
    let mut workflows: Vec<McpWorkflowRow> = catalog
        .flows()?
        .iter()
        .map(|flow| flow_row(store, skill_root, flow))
        .collect();
    workflows.extend(
        catalog
            .templates()?
            .iter()
            .filter(|template| template.pipeline.kind != PipelineKind::Fragment)
            .map(|template| pipeline_row(store, skill_root, &template.pipeline.id)),
    );
    Ok(McpWorkflowsView { workflows })
}

/// Sets or clears the user's list of one workflow and answers its row.
pub fn set_override(
    store: &McpHubStore,
    skill_root: &Path,
    definitions: &BTreeMap<String, McpHubDefinition>,
    kind: McpWorkflowKind,
    id: &str,
    enabled: Option<BTreeSet<String>>,
) -> anyhow::Result<McpWorkflowRow> {
    let catalog = PipelineCatalog::new(skill_root.to_path_buf());
    let flows = catalog.flows()?;
    let templates = catalog.templates()?;
    let row = |store: &McpHubStore| -> anyhow::Result<McpWorkflowRow> {
        match kind {
            McpWorkflowKind::Flow => flows
                .iter()
                .find(|flow| flow.id == id)
                .map(|flow| flow_row(store, skill_root, flow)),
            McpWorkflowKind::Pipeline => templates
                .iter()
                .map(|template| &template.pipeline)
                .find(|pipeline| pipeline.kind != PipelineKind::Fragment && pipeline.id == id)
                .map(|pipeline| pipeline_row(store, skill_root, &pipeline.id)),
        }
        .ok_or_else(|| DomainError::NotFound(format!("{UNKNOWN_WORKFLOW}: {id}")).into())
    };
    let current = row(store)?;
    for server in enabled.iter().flatten() {
        crate::mcp_hub_catalog::check_known(definitions, server)?;
        if current.denied.contains(server) {
            return Err(DomainError::Conflict(format!("{DENIED_SERVER}: {server}")).into());
        }
    }
    store.set_workflow_override(kind, id, enabled)?;
    row(store)
}

#[cfg(test)]
#[path = "../tests/unit/mcp_workflows_tests.rs"]
mod tests;
