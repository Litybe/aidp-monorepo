//! `GET /api/unity/status` and `POST /api/unity/lock/release`.

use crate::flows::FlowEngine;
use crate::http::App;
use crate::models::constants::routes::UNITY_SEGMENT;
use crate::models::constants::unity_routes::*;
use crate::models::ApiError;
use crate::path_segments::api_segments;
use crate::projects::Project;
use crate::unity_lock::resource_key;
use crate::unity_status::{status, CachedProcesses, SystemProcesses, PROCESS_CACHE_TTL};
use aidp_flows::models::constants::resource::UNITY_EDITOR;
use aidp_gateway_base::models::constants::http_api::QUERY_PROJECT;
use aidp_gateway_base::models::constants::http_api::RESULT_SEGMENT;
use aidp_gateway_base::models::constants::http_status::STATUS_ACCEPTED;
use aidp_gateway_base::models::constants::http_status::STATUS_BAD_REQUEST;
use aidp_gateway_base::models::constants::http_status::STATUS_CONFLICT;
use aidp_gateway_base::models::constants::http_status::STATUS_INTERNAL;
use aidp_gateway_base::models::constants::http_status::STATUS_NOT_FOUND;
use aidp_gateway_base::models::constants::http_status::STATUS_OK;
use aidp_gateway_base::models::constants::http_status::STATUS_UNAVAILABLE;
use aidp_unity::models::constants::batch::FILTER_SEPARATOR;
use aidp_unity::models::constants::bridge::TEST_REQUESTS_DIR;
use aidp_unity::models::constants::bridge::TEST_REQUEST_PREFIX;
use aidp_util::names::AIDP_DIR;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use tiny_http::Method;

static PROCESSES: OnceLock<CachedProcesses> = OnceLock::new();

fn processes() -> &'static CachedProcesses {
    PROCESSES.get_or_init(|| CachedProcesses::new(Box::new(SystemProcesses), PROCESS_CACHE_TTL))
}

/// Lists the processes once, so the first status answer finds them.
pub(crate) fn warm_processes() {
    processes().list();
}

/// The project asked for (id or name), else the only registered one; several registered and none asked is a 400.
/// Shared with `memory_routes`.
pub(crate) fn resolve_project(app: &App, requested: Option<&str>) -> Result<Project, (u16, Value)> {
    let mut all = app.projects.list();
    let names = || {
        let names: Vec<&str> = all.iter().map(|project| project.name.as_str()).collect();
        names.join(", ")
    };
    if let Some(name) = requested {
        return app.projects.get(name).ok_or_else(|| {
            ApiError::refused(
                STATUS_NOT_FOUND,
                format!("unknown project `{name}`; registered: {}", names()),
            )
        });
    }
    match all.len() {
        1 => Ok(all.remove(0)),
        0 => Err(ApiError::refused(STATUS_NOT_FOUND, "no project registered")),
        _ => Err(ApiError::refused(
            STATUS_BAD_REQUEST,
            format!(
                "several projects registered: pass `project` (one of: {})",
                names()
            ),
        )),
    }
}

fn get_status(app: &App, requested: Option<&str>) -> (u16, Value) {
    let project = match resolve_project(app, requested) {
        Ok(project) => project,
        Err(reply) => return reply,
    };
    (STATUS_OK, project_status(&project, app.flows.as_ref()))
}

fn get_console(
    app: &App,
    requested: Option<&str>,
    query: &HashMap<String, String>,
) -> (u16, Value) {
    let project = match resolve_project(app, requested) {
        Ok(project) => project,
        Err(reply) => return reply,
    };
    let level = query
        .get(aidp_unity::models::constants::console::QUERY_LEVEL)
        .and_then(|word| aidp_unity::console::level_filter(word));
    let limit = query
        .get(aidp_unity::models::constants::console::QUERY_LIMIT)
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(aidp_unity::models::constants::console::DEFAULT_CONSOLE_LIMIT);
    let log_path = aidp_unity::console::default_editor_log_path();
    let payload = aidp_unity::console::collect_console(
        &project.id,
        std::path::Path::new(project.checkout_path()),
        log_path.as_deref(),
        level,
        limit,
    );
    match serde_json::to_value(payload) {
        Ok(value) => (STATUS_OK, value),
        Err(error) => internal_failure(&error),
    }
}

fn internal_failure(error: &dyn std::fmt::Display) -> (u16, Value) {
    tracing::error!(%error, "unity route failed");
    ApiError::refused(STATUS_INTERNAL, "internal error")
}

/// The body of `GET /api/unity/status` for `project`; shared with the doctor's evidence.
pub fn project_status(project: &Project, flows: Option<&Arc<FlowEngine>>) -> Value {
    let (holder, waiting) = flows.map_or((None, Vec::new()), |engine| {
        let key = resource_key(UNITY_EDITOR, &project.id);
        engine.executor().resources().snapshot(&key)
    });
    status(
        &project.id,
        project.checkout_path(),
        &processes().list(),
        holder.as_ref(),
        &waiting,
    )
}

fn release_lock(app: &App, requested: Option<&str>) -> (u16, Value) {
    let Some(engine) = app.flows.as_ref() else {
        return ApiError::refused(STATUS_UNAVAILABLE, "flow engine unavailable");
    };
    let project = match resolve_project(app, requested) {
        Ok(project) => project,
        Err(reply) => return reply,
    };
    let key = resource_key(UNITY_EDITOR, &project.id);
    let released = engine.executor().release_resource(&key);
    match &released {
        Some(holder) => tracing::warn!(
            resource = %key,
            flow = %holder.flow_key,
            ticket = %holder.ticket_key,
            "unity lock released by hand"
        ),
        None => tracing::info!(resource = %key, "unity lock release requested, nobody held it"),
    }
    (
        STATUS_OK,
        json!({
            "ok": true,
            "released": released.is_some(),
            "resource": key,
            "holder": released,
        }),
    )
}

fn test_dir(project: &Project) -> std::path::PathBuf {
    std::path::Path::new(project.checkout_path())
        .join(AIDP_DIR)
        .join(TEST_RESULTS_DIR)
}

/// `ut-<digits>`: the only ids the daemon mints, so a result path can never leave the results dir.
fn valid_request_id(id: &str) -> bool {
    id.strip_prefix(TEST_REQUEST_PREFIX)
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The filter names of the body: a `;`-separated string or an array; empty means the whole suite.
fn test_filter(body: &Value) -> Vec<String> {
    let names: Vec<String> = match body.get(KEY_FILTER) {
        Some(Value::String(text)) => text.split(FILTER_SEPARATOR).map(str::to_string).collect(),
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    };
    names
        .into_iter()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .collect()
}

/// `POST /api/unity/tests`: drops a request file for `Aidp.Playtest.Editor.TestGate` (same bridge as `unity_tests.py`).
fn start_tests(app: &App, requested: Option<&str>, body: &Value) -> (u16, Value) {
    let project = match resolve_project(app, requested) {
        Ok(project) => project,
        Err(reply) => return reply,
    };
    let Some(mode) = body
        .get(KEY_MODE)
        .and_then(Value::as_str)
        .filter(|m| MODES.contains(m))
    else {
        return ApiError::refused(STATUS_BAD_REQUEST, "`mode` must be EditMode or PlayMode");
    };
    if let Some(engine) = app.flows.as_ref() {
        let key = resource_key(UNITY_EDITOR, &project.id);
        if let (Some(holder), _) = engine.executor().resources().snapshot(&key) {
            return ApiError::refused(
                STATUS_CONFLICT,
                format!("unity editor locked by {}", holder.ticket_key),
            );
        }
    }
    let id = format!(
        "{TEST_REQUEST_PREFIX}{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    );
    let dir = test_dir(&project).join(TEST_REQUESTS_DIR);
    let file = dir.join(format!("{id}-{mode}.json"));
    let filter = test_filter(body);
    let content = if filter.is_empty() {
        json!({})
    } else {
        json!({ KEY_FILTER: filter })
    };
    let written = std::fs::create_dir_all(&dir)
        .and_then(|()| aidp_util::fs::write_atomic(&file, content.to_string().as_bytes()));
    match written {
        Ok(()) => (STATUS_ACCEPTED, json!({ KEY_ID: id, KEY_MODE: mode })),
        Err(error) => internal_failure(&error),
    }
}

/// `GET /api/unity/tests/result?id=&mode=`: the bridge's result, or `{ "pending": true }`.
fn test_result(
    app: &App,
    requested: Option<&str>,
    query: &HashMap<String, String>,
) -> (u16, Value) {
    let project = match resolve_project(app, requested) {
        Ok(project) => project,
        Err(reply) => return reply,
    };
    let id = query.get(KEY_ID).map_or("", String::as_str);
    let mode = query.get(KEY_MODE).map_or("", String::as_str);
    if !valid_request_id(id) || !MODES.contains(&mode) {
        return ApiError::refused(STATUS_BAD_REQUEST, "`id` or `mode` invalid");
    }
    let file = test_dir(&project).join(format!("{id}-{mode}.json"));
    match std::fs::read_to_string(file).map(|t| serde_json::from_str::<Value>(&t)) {
        Ok(Ok(result)) => (STATUS_OK, json!({ KEY_PENDING: false, KEY_RESULT: result })),
        _ => (STATUS_OK, json!({ KEY_PENDING: true })),
    }
}

/// Answers the `/api/unity` routes; `None` for any other path.
pub fn handle(
    app: &App,
    method: &Method,
    path: &str,
    query: &HashMap<String, String>,
    body: &Value,
) -> Option<(u16, Value)> {
    let segments = api_segments(path);
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    let requested = query
        .get(QUERY_PROJECT)
        .map(String::as_str)
        .or_else(|| body.get(QUERY_PROJECT).and_then(Value::as_str))
        .filter(|name| !name.is_empty());
    match (method, segments.as_slice()) {
        (Method::Get, [UNITY_SEGMENT, STATUS_SEGMENT]) => Some(get_status(app, requested)),
        (Method::Get, [UNITY_SEGMENT, CONSOLE_SEGMENT]) => Some(get_console(app, requested, query)),
        (Method::Post, [UNITY_SEGMENT, TESTS_SEGMENT]) => Some(start_tests(app, requested, body)),
        (Method::Get, [UNITY_SEGMENT, TESTS_SEGMENT, RESULT_SEGMENT]) => {
            Some(test_result(app, requested, query))
        }
        (Method::Post, [UNITY_SEGMENT, LOCK_SEGMENT, RELEASE_SEGMENT]) => {
            Some(release_lock(app, requested))
        }
        _ => None,
    }
}
