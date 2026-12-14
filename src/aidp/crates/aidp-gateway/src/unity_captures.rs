//! Playtest captures of a project: `GET /api/unity/playtest/captures` lists the PNG and GIF of the
//! latest result, `GET /api/unity/playtest/files/*path` serves one, confined to the results folder.

use crate::http::App;
use crate::models::constants::unity_captures::{
    API_PREFIX, CAPTURES_SEGMENT, FIELD_FILES, FIELD_ID, FIELD_KIND, FIELD_PASSED, FIELD_PATH,
    FIELD_SIZE, FILES_PREFIX, NO_FILE, PLAYTEST_SEGMENT, QUERY_PROJECT, STATUS_NOT_FOUND,
    STATUS_OK, UNITY_SEGMENT,
};
use crate::run_files::{kind_of, list_files, read_file, FileKind, RunFilesReply};
use crate::unity_routes::resolve_project;
use crate::unity_status::{last_playtest, playtest_results_dir};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use tiny_http::Method;

fn safe_id(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('.') && !id.contains(['/', '\\'])
}

/// `{ id, passed, files: [{ path, size, kind }] }` of the latest playtest; `path` is relative to the results folder.
pub fn latest_captures(project: &Path) -> Value {
    let last = last_playtest(project);
    let id = last
        .get(FIELD_ID)
        .and_then(Value::as_str)
        .filter(|id| safe_id(id));
    let Some(id) = id else {
        return json!({ FIELD_ID: Value::Null, FIELD_PASSED: Value::Null, FIELD_FILES: [] });
    };
    let files: Vec<Value> = list_files(&playtest_results_dir(project).join(id))
        .into_iter()
        .filter(|file| matches!(kind_of(&file.path), FileKind::Png | FileKind::Gif))
        .map(|file| json!({ FIELD_PATH: format!("{id}/{}", file.path), FIELD_SIZE: file.size, FIELD_KIND: file.kind }))
        .collect();
    json!({ FIELD_ID: id, FIELD_PASSED: last.get(FIELD_PASSED), FIELD_FILES: files })
}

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
    let list = matches!(
        segments.as_slice(),
        [UNITY_SEGMENT, PLAYTEST_SEGMENT, CAPTURES_SEGMENT]
    );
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

#[cfg(test)]
#[path = "../tests/unit/unity_captures_tests.rs"]
mod tests;
