//! Local views: `POST /api/local-view` turns an HTML or SVG file under the allowed roots into a
//! token URL, `GET /api/local-view/:token/*path` serves the files under that file's directory.

use crate::http::App;
use crate::models::constants::local_view::*;
use crate::models::constants::static_ui::{CACHE_REVALIDATE, SEGMENT_SEPARATOR};
use crate::models::local_view_request::LocalViewRequest;
use crate::models::local_view_response::LocalViewResponse;
use crate::models::static_file::StaticFile;
use crate::run_files::{content_type_of, RunFilesReply, MAX_FILE_BYTES};
use crate::session_images::{guard_path, Refusal};
use crate::session_text_files::is_denied_name;
use crate::static_ui::decode_segments;
use std::path::{Path, PathBuf};
use tiny_http::Method;

const STATUS_OK: u16 = 200;
const STATUS_BAD_REQUEST: u16 = 400;
const STATUS_FORBIDDEN: u16 = 403;
const STATUS_NOT_FOUND: u16 = 404;
const STATUS_TOO_LARGE: u16 = 413;
const STATUS_UNSUPPORTED: u16 = 415;
const STATUS_UNAVAILABLE: u16 = 503;

fn extension_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_viewable_name(name: &str) -> bool {
    ROOT_EXTENSIONS.contains(&extension_of(name).as_str()) && !is_denied_name(name)
}

/// True for a `GET` of a view URL: the token in the path stands for the authentication header.
pub fn is_view_get(method: &Method, path: &str) -> bool {
    matches!(method, Method::Get | Method::Head) && path.starts_with(URL_PREFIX)
}

fn percent_encode(segment: &str) -> String {
    segment
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || PERCENT_SAFE.contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

fn refusal_reply(refusal: Refusal) -> RunFilesReply {
    match refusal {
        Refusal::BadRequest(message) => RunFilesReply::Error(STATUS_BAD_REQUEST, message),
        Refusal::Forbidden(message) => RunFilesReply::Error(STATUS_FORBIDDEN, message),
        Refusal::NotFound => RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE),
        Refusal::TooLarge => RunFilesReply::Error(STATUS_TOO_LARGE, TOO_LARGE),
        Refusal::Unsupported(message) => RunFilesReply::Error(STATUS_UNSUPPORTED, message),
    }
}

fn allowed_roots(app: &App) -> Vec<PathBuf> {
    let project_paths: Vec<PathBuf> = app
        .projects
        .list()
        .iter()
        .map(|project| PathBuf::from(&project.path))
        .collect();
    crate::workspace_resolver::image_base_roots(&project_paths, Some(&app.vault_root))
}

/// Registers the directory of the viewable file `body` names and answers its URL.
pub fn open_view(app: &App, body: serde_json::Value) -> RunFilesReply {
    let Ok(request) = serde_json::from_value::<LocalViewRequest>(body) else {
        return RunFilesReply::Error(STATUS_BAD_REQUEST, INVALID_BODY);
    };
    let file = match guard_path(
        &request.path,
        &allowed_roots(app),
        is_viewable_name,
        NOT_VIEWABLE_REASON,
    ) {
        Ok(file) => file,
        Err(refusal) => return refusal_reply(refusal),
    };
    let (Some(directory), Some(name)) = (file.parent(), file.file_name()) else {
        return RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE);
    };
    let Some(token) = app.local_views.register(directory.to_path_buf()) else {
        return RunFilesReply::Error(STATUS_UNAVAILABLE, TOO_MANY_VIEWS);
    };
    let url = format!(
        "{URL_PREFIX}{token}{SEGMENT_SEPARATOR}{}",
        percent_encode(&name.to_string_lossy())
    );
    RunFilesReply::Json(
        STATUS_OK,
        serde_json::to_value(LocalViewResponse { url }).unwrap_or_default(),
    )
}

/// The canonical file under `directory` that `segments` name, with its path relative to it.
fn resolve(directory: &Path, segments: &[String]) -> Option<(PathBuf, String)> {
    let root = directory.canonicalize().ok()?;
    let mut target = root.clone();
    target.extend(segments);
    let resolved = target.canonicalize().ok().filter(|found| found.is_file())?;
    let plain = aidp_state::plain_path(&resolved)
        .to_string_lossy()
        .into_owned();
    let plain_root = aidp_state::plain_path(&root).to_string_lossy().into_owned();
    let relative = aidp_state::plain_path::path_under(&plain, &plain_root)?;
    Some((
        resolved,
        relative.trim_start_matches(['/', '\\']).to_string(),
    ))
}

fn with_height_script(bytes: Vec<u8>) -> Vec<u8> {
    match String::from_utf8(bytes) {
        Ok(text) => {
            let at = text.to_ascii_lowercase().rfind(BODY_CLOSE_TAG);
            let (head, tail) = text.split_at(at.unwrap_or(text.len()));
            format!("{head}{HEIGHT_SCRIPT}{tail}").into_bytes()
        }
        Err(error) => error.into_bytes(),
    }
}

fn serve(directory: &Path, segments: &[String]) -> RunFilesReply {
    if segments.iter().any(|segment| is_denied_name(segment)) {
        return RunFilesReply::Error(STATUS_FORBIDDEN, DENIED_FILE);
    }
    let Some((resolved, relative)) = resolve(directory, segments) else {
        return RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE);
    };
    if is_denied_name(&relative) {
        return RunFilesReply::Error(STATUS_FORBIDDEN, DENIED_FILE);
    }
    let name = segments.last().map_or("", String::as_str);
    let too_large = std::fs::metadata(&resolved).map_or(true, |meta| meta.len() > MAX_FILE_BYTES);
    if too_large {
        return RunFilesReply::Error(STATUS_TOO_LARGE, TOO_LARGE);
    }
    let Ok(mut bytes) = std::fs::read(&resolved) else {
        return RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE);
    };
    if HTML_EXTENSIONS.contains(&extension_of(name).as_str()) {
        bytes = with_height_script(bytes);
    }
    RunFilesReply::File(StaticFile {
        bytes,
        content_type: content_type_of(name),
        cache_control: CACHE_REVALIDATE,
        content_encoding: None,
        content_disposition: None,
        content_security_policy: Some(CONTENT_SECURITY_POLICY),
    })
}

fn serve_view(app: &App, path: &str) -> RunFilesReply {
    let rest = path.strip_prefix(URL_PREFIX).unwrap_or_default();
    let (token, file) = rest.split_once(SEGMENT_SEPARATOR).unwrap_or((rest, ""));
    let Some(directory) = app.local_views.directory(token) else {
        return RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE);
    };
    match decode_segments(file).filter(|segments| !segments.is_empty()) {
        Some(segments) => serve(&directory, &segments),
        None => RunFilesReply::Error(STATUS_NOT_FOUND, NO_FILE),
    }
}

/// Answers `POST /api/local-view` and `GET /api/local-view/:token/*path`, `None` for any other request.
pub fn handle(
    app: &App,
    method: &Method,
    path: &str,
    body: &serde_json::Value,
) -> Option<RunFilesReply> {
    let trimmed = path.trim_end_matches(SEGMENT_SEPARATOR);
    if *method == Method::Post && trimmed == URL_PREFIX.trim_end_matches(SEGMENT_SEPARATOR) {
        return Some(open_view(app, body.clone()));
    }
    is_view_get(method, path).then(|| serve_view(app, path))
}

#[cfg(test)]
#[path = "../tests/unit/local_view_tests.rs"]
mod tests;
