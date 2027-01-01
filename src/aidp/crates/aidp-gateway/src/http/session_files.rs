//! The uploads, files, changes, git operations and pull request of a session.

use super::*;
use crate::lenient_body::lenient_body;
use crate::models::constants::routes::MIME_PLAIN;
use crate::models::upload_request::UploadRequest;

pub(super) fn upload_file(app: &Arc<App>, id: &str, body: Value) -> anyhow::Result<Reply> {
    let upload: UploadRequest = lenient_body(&body);
    let (name, data) = (upload.filename.as_str(), upload.data_base64.as_str());
    if name.trim().is_empty() || data.is_empty() {
        return Ok(err(STATUS_BAD_REQUEST, "filename and dataBase64 required"));
    }
    Ok(match app.sessions.save_upload(id, name, data) {
        Ok(path) => Reply::Json(STATUS_OK, json!({ "path": path.to_string_lossy() })),
        Err(error) => err(STATUS_BAD_REQUEST, error.to_string()),
    })
}

pub(super) fn session_changes(app: &Arc<App>, id: &str, q: &HashMap<String, String>) -> Reply {
    match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            let cwd = std::path::Path::new(&rec.cwd);
            if let Some(f) = text_param(q, "file") {
                let base = rec.start_sha.as_deref().unwrap_or("");
                match aidp_gateway_sessions::changes::file_diff(cwd, base, &f) {
                    Some(diff) => Reply::Text(STATUS_OK, diff, MIME_PLAIN),
                    None => err(STATUS_NOT_FOUND, "no diff for that file"),
                }
            } else {
                let want_pr = flag_param(q, "pr", true);
                let body = aidp_gateway_sessions::changes::build_response(
                    cwd,
                    &rec.id,
                    rec.start_sha.as_deref(),
                    want_pr,
                );
                Reply::Json(STATUS_OK, body)
            }
        }
    }
}

pub(super) fn session_diff(
    app: &Arc<App>,
    id: &str,
    q: &HashMap<String, String>,
) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            let cwd = std::path::Path::new(&rec.cwd);
            let scope = text_param(q, "scope").unwrap_or_default();
            let scope =
                aidp_gateway_sessions::models::enums::diff_scope::DiffScope::from_query(&scope);
            let diff = aidp_gateway_sessions::changes::build_scoped_diff(
                cwd,
                rec.start_sha.as_deref(),
                scope,
            );
            Reply::Json(STATUS_OK, serde_json::to_value(diff)?)
        }
    })
}

pub(super) fn git_paths_operation(app: &Arc<App>, id: &str, op: &str, body: Value) -> Reply {
    match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => match parse_body::<crate::models::git_path_request::GitPathRequest>(body) {
            Err(error) => api_err(error),
            Ok(request) => {
                let cwd = std::path::Path::new(&rec.cwd);
                let done = match op {
                    "stage" => crate::session_git_ops::stage_file(cwd, &request.path),
                    "unstage" => crate::session_git_ops::unstage_file(cwd, &request.path),
                    _ => crate::session_git_ops::revert_file(cwd, &request.path),
                };
                match done {
                    Ok(()) => ok(),
                    Err(message) => err(STATUS_BAD_REQUEST, message),
                }
            }
        },
    }
}

pub(super) fn git_commit(app: &Arc<App>, id: &str, body: Value) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            match parse_body::<crate::models::git_commit_request::GitCommitRequest>(body) {
                Err(error) => api_err(error),
                Ok(request) => match crate::session_git_ops::commit_staged(
                    std::path::Path::new(&rec.cwd),
                    &request.message,
                ) {
                    Ok(summary) => Reply::Json(
                        STATUS_OK,
                        serde_json::to_value(
                            crate::models::git_commit_response::GitCommitResponse { summary },
                        )?,
                    ),
                    Err(message) => err(STATUS_BAD_REQUEST, message),
                },
            }
        }
    })
}

pub(super) fn list_workspace_files(
    app: &Arc<App>,
    id: &str,
    q: &HashMap<String, String>,
) -> anyhow::Result<Reply> {
    workspace_files(
        app.sessions.get(id).map(|record| record.cwd),
        SESSION_NOT_FOUND,
        q,
    )
}

pub(super) fn session_file(app: &Arc<App>, id: &str, q: &HashMap<String, String>) -> Reply {
    match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            let download = flag_param(q, "download", false);
            let roots = session_file_roots(app, id, &rec.cwd, download);
            match crate::session_media::read_session_file(
                &text_param(q, "path").unwrap_or_default(),
                &roots,
                download,
            ) {
                Ok(file) => Reply::Static(file),
                Err(refusal) => refusal_reply(refusal),
            }
        }
    }
}

pub(super) fn session_file_text(app: &Arc<App>, id: &str, q: &HashMap<String, String>) -> Reply {
    match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            let roots = session_file_roots(app, id, &rec.cwd, true);
            match crate::session_text_files::read_text(
                &text_param(q, "path").unwrap_or_default(),
                &roots,
            ) {
                Ok(text) => Reply::Text(STATUS_OK, text, MIME_PLAIN),
                Err(refusal) => refusal_reply(refusal),
            }
        }
    }
}

pub(super) fn session_elements(app: &Arc<App>, id: &str) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            let attachments =
                crate::session_elements::attachments_in(&app.sessions.uploads_dir(id));
            let elements = crate::session_elements::elements_from_events(
                &app.sessions.events(id),
                &rec.cwd,
                attachments,
            );
            Reply::Json(STATUS_OK, serde_json::to_value(elements)?)
        }
    })
}

pub(super) fn session_pr(
    app: &Arc<App>,
    id: &str,
    q: &HashMap<String, String>,
) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            let cwd = std::path::Path::new(&rec.cwd);
            let refresh = flag_param(q, QUERY_REFRESH, false);
            let Some(branch) = aidp_gateway_sessions::changes::current_branch(cwd)
                .filter(|branch| !aidp_gateway_flows::prs::is_detached_head(branch))
            else {
                return Ok(Reply::Json(STATUS_OK, Value::Null));
            };
            match aidp_gateway_flows::prs::handle_branch_pr_cached(
                &app.pr_status,
                cwd,
                &branch,
                refresh,
            ) {
                Ok(Some(status)) => Reply::Json(
                    STATUS_OK,
                    serde_json::to_value(aidp_gateway_flows::prs::session_pr_from_status(
                        &branch, &status,
                    ))?,
                ),
                Ok(None) => Reply::Json(STATUS_OK, Value::Null),
                Err(error) => Reply::Json(error.status(), error.body()),
            }
        }
    })
}

pub(super) fn session_git(
    app: &Arc<App>,
    id: &str,
    q: &HashMap<String, String>,
) -> anyhow::Result<Reply> {
    Ok(match app.sessions.get(id) {
        None => err(STATUS_NOT_FOUND, SESSION_NOT_FOUND),
        Some(rec) => {
            let refresh = flag_param(q, QUERY_REFRESH, false);
            let git = aidp_gateway_flows::prs::session_git(
                &app.pr_status,
                std::path::Path::new(&rec.cwd),
                refresh,
            );
            Reply::Json(STATUS_OK, serde_json::to_value(git)?)
        }
    })
}

/// The roots a session may serve files from; `with_uploads` adds the folder of its attachments.
fn session_file_roots(app: &App, id: &str, cwd: &str, with_uploads: bool) -> Vec<PathBuf> {
    let project_paths: Vec<PathBuf> = app
        .projects
        .list()
        .iter()
        .map(|project| PathBuf::from(&project.path))
        .collect();
    let base = aidp_gateway_sessions::workspace_resolver::image_base_roots(
        &project_paths,
        app.vault_root.as_deref(),
    );
    let mut roots =
        aidp_gateway_sessions::session_images::image_roots(&base, app.sessions.images_dir(id), cwd);
    if with_uploads {
        roots.push(app.sessions.uploads_dir(id));
    }
    roots
}

fn refusal_reply(refusal: aidp_gateway_sessions::session_images::Refusal) -> Reply {
    use aidp_gateway_sessions::session_images::Refusal;
    match refusal {
        Refusal::BadRequest(message) => err(STATUS_BAD_REQUEST, message),
        Refusal::Forbidden(message) => err(STATUS_FORBIDDEN, message),
        Refusal::NotFound => err(STATUS_NOT_FOUND, "file not found"),
        Refusal::TooLarge => err(STATUS_TOO_LARGE, "file too large"),
        Refusal::Unsupported(message) => err(STATUS_UNSUPPORTED, message),
    }
}
