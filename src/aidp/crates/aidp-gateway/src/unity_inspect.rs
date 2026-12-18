//! Static inspection of a project's `Assets/`: `GET /api/unity/{health,deps,sprites,audio}` and
//! `GET /api/unity/file?path=Assets/...`, which serves one media file confined to `Assets/`.

use crate::http::App;
use crate::models::constants::static_ui::CACHE_REVALIDATE;
use crate::models::static_file::StaticFile;
use crate::run_files::{RunFilesReply, MAX_FILE_BYTES};
use crate::unity_routes::resolve_project;
use aidp_unity::inspect::{inspect_audio, inspect_dependencies, inspect_health, inspect_sprites};
use aidp_unity::UnityError;
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use tiny_http::Method;

const API_PREFIX: &str = "/api";
const UNITY_SEGMENT: &str = "unity";
const QUERY_PROJECT: &str = "project";
const QUERY_PATH: &str = "path";
const ASSETS_DIR: &str = "Assets";
const STATUS_OK: u16 = 200;
const STATUS_BAD_REQUEST: u16 = 400;
const STATUS_NOT_FOUND: u16 = 404;
const STATUS_TOO_LARGE: u16 = 413;
const STATUS_INTERNAL: u16 = 500;
const NO_FILE: &str = "file not found";
const TOO_LARGE: &str = "file too large";
const MIME_TYPES: [(&str, &str); 7] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("mp3", "audio/mpeg"),
];
const MIME_AIFF: (&str, &str) = ("aiff", "audio/aiff");

fn mime_of(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    MIME_TYPES
        .iter()
        .chain(std::iter::once(&MIME_AIFF))
        .find(|(e, _)| *e == ext)
        .map(|(_, mime)| *mime)
}

/// The regular file `rel` (`Assets/...`) names under `project`, `None` when it is not a plain relative
/// path inside `Assets/`, crosses a symbolic link or escapes the folder.
pub(crate) fn resolve_asset(project: &Path, rel: &str) -> Option<PathBuf> {
    if rel.contains('\0') || rel.contains('\\') {
        return None;
    }
    let relative = Path::new(rel);
    let mut parts = relative.components();
    if !matches!(parts.next(), Some(Component::Normal(first)) if first == ASSETS_DIR)
        || !parts.all(|c| matches!(c, Component::Normal(_)))
        || relative.components().count() < 2
    {
        return None;
    }
    let mut current = project.to_path_buf();
    for part in relative.components() {
        current.push(part);
        if std::fs::symlink_metadata(&current)
            .ok()?
            .file_type()
            .is_symlink()
        {
            return None;
        }
    }
    let assets = project.join(ASSETS_DIR).canonicalize().ok()?;
    let resolved = current.canonicalize().ok()?;
    (resolved.starts_with(assets) && resolved.is_file()).then_some(resolved)
}

fn read_asset(project: &Path, rel: &str) -> RunFilesReply {
    let Some(file) = resolve_asset(project, rel) else {
        return RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE);
    };
    let Some(content_type) = mime_of(&file) else {
        return RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE);
    };
    match std::fs::metadata(&file) {
        Ok(meta) if meta.len() > MAX_FILE_BYTES => {
            return RunFilesReply::Error(STATUS_TOO_LARGE, TOO_LARGE)
        }
        Ok(_) => {}
        Err(_) => return RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE),
    }
    match std::fs::read(&file) {
        Ok(bytes) => RunFilesReply::File(StaticFile {
            bytes,
            content_type,
            cache_control: CACHE_REVALIDATE,
            content_encoding: None,
            content_disposition: None,
        }),
        Err(_) => RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE),
    }
}

fn json_reply<T: Serialize>(result: Result<T, UnityError>) -> RunFilesReply {
    match result {
        Ok(value) => RunFilesReply::Json(STATUS_OK, json!(value)),
        Err(error) => {
            let status = if matches!(error, UnityError::InvalidValue { .. }) {
                STATUS_BAD_REQUEST
            } else {
                STATUS_INTERNAL
            };
            RunFilesReply::Json(status, json!({ "error": error.to_string() }))
        }
    }
}

/// Answers the inspection routes, `None` for any other request.
pub fn handle(
    app: &App,
    method: &Method,
    path: &str,
    query: &HashMap<String, String>,
) -> Option<RunFilesReply> {
    if *method != Method::Get {
        return None;
    }
    let rest = path
        .strip_prefix(API_PREFIX)
        .unwrap_or(path)
        .trim_matches('/');
    let segments: Vec<&str> = rest.split('/').collect();
    let [UNITY_SEGMENT, what @ ("health" | "deps" | "sprites" | "audio" | "file")] =
        segments.as_slice()
    else {
        return None;
    };
    let requested = query
        .get(QUERY_PROJECT)
        .map(String::as_str)
        .filter(|name| !name.is_empty());
    let project = match resolve_project(app, requested) {
        Ok(project) => project,
        Err((status, body)) => return Some(RunFilesReply::Json(status, body)),
    };
    let root = Path::new(project.checkout_path());
    let asset = query.get(QUERY_PATH).map_or("", String::as_str);
    Some(match *what {
        "health" => json_reply(inspect_health(root)),
        "sprites" => json_reply(inspect_sprites(root)),
        "audio" => json_reply(inspect_audio(root)),
        "deps" => json_reply(inspect_dependencies(root, asset)),
        _ => read_asset(root, asset),
    })
}

#[cfg(test)]
#[path = "../tests/unit/unity_inspect_tests.rs"]
mod tests;
