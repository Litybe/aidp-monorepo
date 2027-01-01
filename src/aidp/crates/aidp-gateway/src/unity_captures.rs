//! Playtest captures routes: `GET /api/unity/playtest/captures` lists the latest result's captures,
//! `GET /api/unity/playtest/files/*path` serves one, confined to the results folder.

use crate::app_state::App;
use crate::models::constants::routes::UNITY_SEGMENT;
use crate::models::constants::unity_captures::FILES_PREFIX;
use crate::request_project::resolve_project;
use crate::run_files::{read_file, RunFilesReply};
use aidp_gateway_base::models::constants::http_api::NO_FILE;
use aidp_gateway_base::models::constants::http_api::QUERY_PROJECT;
use aidp_gateway_base::models::constants::{
    http_status::{STATUS_NOT_FOUND, STATUS_OK},
    static_ui::API_PREFIX,
};
use aidp_unity::captures::latest_captures;
use aidp_unity::status::playtest_results_dir;
use std::collections::HashMap;
use std::path::Path;
use tiny_http::Method;

/// Answers the playtest captures routes, `None` for any other request.
pub fn handle(
    app: &App,
    method: &Method,
    path: &str,
    query: &HashMap<String, String>,
) -> Option<RunFilesReply> {
    if *method != Method::Get {
        return None;
    }
    let rest = path.strip_prefix(API_PREFIX).unwrap_or(path);
    let segments: Vec<&str> = rest.trim_matches('/').split('/').collect();
    let list = matches!(segments.as_slice(), [UNITY_SEGMENT, "playtest", "captures"]);
    let file = rest.strip_prefix(FILES_PREFIX);
    if !list && file.is_none() {
        return None;
    }
    let requested = query
        .get(QUERY_PROJECT)
        .map(String::as_str)
        .filter(|name| !name.is_empty());
    let project = match resolve_project(app, requested) {
        Ok(project) => project,
        Err((status, body)) => return Some(RunFilesReply::Json(status, body)),
    };
    let root = Path::new(project.checkout_path());
    match file {
        Some(raw) if !raw.is_empty() => Some(read_file(&playtest_results_dir(root), raw)),
        Some(_) => Some(RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE)),
        None => Some(RunFilesReply::Json(STATUS_OK, latest_captures(root))),
    }
}
