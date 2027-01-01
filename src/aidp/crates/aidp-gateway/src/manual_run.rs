//! Manual launches: the extras of `POST /api/tickets/:key/start` (flow override, run identifiers)
//! and the ticketless `POST /api/runs/start`.

use crate::launch_gates::TEMPLATE_FIELD;
use crate::models::dispatch_report::DispatchReport;
use aidp_core::domain_error::DomainError;
use aidp_core::models::constants::run_inputs::INPUT_TRACK;
use aidp_core::models::enums::pipeline_kind::PipelineKind;
use aidp_core::pipeline;
use aidp_gateway_base::models::api_error::ApiError;
use aidp_gateway_base::models::constants::http_api::{QUERY_PROJECT, RUNS_SEGMENT};
use aidp_gateway_base::models::constants::http_status::STATUS_ACCEPTED;
use aidp_gateway_base::models::enums::{api_status::ApiStatus, origin_kind::OriginKind};
use aidp_gateway_base::models::native_run_start::StartNativeRun;
use aidp_gateway_base::models::origin::Origin;
use aidp_gateway_base::path_segments::api_segments;
use aidp_gateway_runs::native_runs::NativeRunManager;
use aidp_gateway_sessions::projects::Project;
use aidp_tickets::models::track::Track;
use aidp_tickets::store::TicketStore;
use aidp_util::names::{PROJECT_FLOW_DIR, TEMPLATES_DIR};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiny_http::Method;

const START_SEGMENT: &str = "start";
const RUN_ID_FIELD: &str = "runId";

fn bad_request(message: impl ToString) -> (u16, Value) {
    ApiError::new(ApiStatus::BadRequest, message).reply()
}

/// Refuses a `flow` override that is not a flow of the catalogue.
pub(crate) fn check_flow(skill_root: Option<PathBuf>, flow: &str) -> anyhow::Result<()> {
    let root = skill_root.ok_or_else(|| anyhow::anyhow!("unknown flow `{flow}`: no catalogue"))?;
    match crate::models::pipeline_catalog::PipelineCatalog::new(root).flow(flow) {
        Ok(_) => Ok(()),
        Err(error)
            if matches!(
                error.downcast_ref::<DomainError>(),
                Some(DomainError::NotFound(_))
            ) =>
        {
            anyhow::bail!("unknown flow `{flow}`")
        }
        Err(error) => Err(error),
    }
}

/// Adds `flowKey` (the flow run driving the ticket) and `runId` (its native run) to the report
/// of a manual start that launched `key`; adds nothing when neither exists.
pub(crate) fn attach_launch(store: &TicketStore, key: &str, report: &mut Value) {
    let outcome = DispatchReport::deserialize(&*report).unwrap_or_default();
    if !outcome.launched.iter().any(|launched| launched == key) {
        return;
    }
    let Ok((ticket, _, _)) = store.get(key) else {
        return;
    };
    let Some(object) = report.as_object_mut() else {
        return;
    };
    if ticket.autopilot.flow.is_some() {
        object.insert("flowKey".to_string(), json!(key));
    }
    if let Some(run_id) = ticket.autopilot.run_id {
        object.insert(RUN_ID_FIELD.to_string(), json!(run_id));
    }
}

/// The path of template `id`, looked up like the native executor does.
fn find_template(manager: &NativeRunManager, project: &Project, id: &str) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(root) = manager.skill_root() {
        roots.push(root.join(TEMPLATES_DIR));
    }
    roots.push(Path::new(&project.path).join(PROJECT_FLOW_DIR));
    let refs: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();
    pipeline::discover(&refs)
        .ok()?
        .into_iter()
        .find(|(candidate, _)| candidate == id)
        .map(|(_, path)| path)
}

/// Reads the `inputs` object of a body.
fn body_inputs(body: &Value) -> Result<BTreeMap<String, Value>, (u16, Value)> {
    match body.get("inputs") {
        None | Some(Value::Null) => Ok(BTreeMap::new()),
        Some(Value::Object(map)) => Ok(map.clone().into_iter().collect()),
        Some(_) => Err(bad_request("inputs must be an object")),
    }
}

/// Starts a native run of a pipeline in `project`, with no ticket behind it.
pub fn start_run(manager: &Arc<NativeRunManager>, project: &Project, body: &Value) -> (u16, Value) {
    let Some(template) = body[TEMPLATE_FIELD]
        .as_str()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return bad_request("template is required");
    };
    let mut inputs = match body_inputs(body) {
        Ok(inputs) => inputs,
        Err(refusal) => return refusal,
    };
    if let Some(track) = body[INPUT_TRACK]
        .as_str()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        match track.parse::<Track>() {
            Ok(track) => {
                inputs
                    .entry(INPUT_TRACK.to_string())
                    .or_insert_with(|| json!(track.as_str()));
            }
            Err(error) => return bad_request(error),
        }
    }
    let Some(path) = find_template(manager, project, template) else {
        return bad_request(format!("unknown template `{template}`"));
    };
    let pipe = match pipeline::load(&path) {
        Ok(pipe) => pipe,
        Err(error) => return bad_request(error),
    };
    if pipe.kind == PipelineKind::Fragment {
        return bad_request(format!(
            "template `{template}` is a fragment, not a pipeline"
        ));
    }
    if let Err(error) = pipeline::validate_inputs(&pipe, &inputs) {
        return bad_request(error);
    }
    let request = StartNativeRun {
        project_id: project.id.clone(),
        template_id: template.to_string(),
        inputs,
        origin: Some(Origin::new(OriginKind::Api.as_str())),
        ..StartNativeRun::default()
    };
    match manager.start(request) {
        Ok(run_id) => (STATUS_ACCEPTED, json!({ RUN_ID_FIELD: run_id })),
        Err(error) => {
            let api = ApiError::from(&error);
            api.reply()
        }
    }
}

/// Answers `POST /api/runs/start`; `None` for any other route.
pub(crate) fn handle(
    app: &crate::app_state::App,
    method: &Method,
    path: &str,
    body: &Value,
) -> Option<(u16, Value)> {
    let segments = api_segments(path);
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    if *method != Method::Post || segments != [RUNS_SEGMENT, START_SEGMENT] {
        return None;
    }
    let requested = body
        .get(QUERY_PROJECT)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let project = match crate::request_project::resolve_project(app, requested) {
        Ok(project) => project,
        Err(reply) => return Some(reply),
    };
    Some(start_run(&app.native_runs, &project, body))
}

#[cfg(test)]
#[path = "../tests/unit/manual_run_tests.rs"]
mod tests;
