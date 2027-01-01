//! Projects and the GitHub repositories they come from.

use super::*;
use crate::lenient_body::lenient_body;
use crate::models::add_project_request::AddProjectRequest;
use crate::models::discover_projects_request::DiscoverProjectsRequest;
use crate::models::import_projects_request::ImportProjectsRequest;
use aidp_gateway_base::models::enums::store_error::StoreError;
use aidp_gateway_sessions::models::enums::project_path_error::ProjectPathError;
use aidp_util::carried_error::CarriedError;

pub(super) fn route(request: ApiRequest<'_>) -> anyhow::Result<Reply> {
    let ApiRequest {
        app,
        method,
        segs,
        q,
        body,
        ..
    } = request;
    let qs = |key: &str| text_param(q, key);
    Ok(match (method.clone(), segs) {
        (Method::Get, ["projects", id, "files", "list"]) => workspace_files(
            app.projects.get(id).map(|project| project.path),
            PROJECT_NOT_FOUND,
            q,
        )?,
        (Method::Get, ["projects"]) => Reply::Json(STATUS_OK, json!(app.projects.list())),
        (Method::Post, ["projects"]) => {
            let asked: AddProjectRequest = lenient_body(&body);
            let path = asked
                .path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow!(PATH_REQUIRED_MESSAGE))?;
            saved(app.projects.try_add(path))
        }
        (Method::Post, ["projects", "discover"]) => {
            let asked: DiscoverProjectsRequest = lenient_body(&body);
            let requested: Vec<PathBuf> = asked
                .roots
                .iter()
                .filter_map(Value::as_str)
                .map(PathBuf::from)
                .collect();
            let roots = if requested.is_empty() {
                app.projects.parent_roots()
            } else {
                requested
            };
            let vault = app.vault_root.as_deref();
            saved(app.projects.try_discover(&roots, vault))
        }
        (Method::Post, ["projects", "clone"]) => {
            let request: crate::models::clone_request::CloneRequest = serde_json::from_value(body)
                .unwrap_or(crate::models::clone_request::CloneRequest {
                    repo: String::new(),
                });
            let repo = request.repo.trim();
            let name = match crate::github_repos::validate_repo(repo) {
                Ok(name) => name,
                Err(message) => return Ok(err(STATUS_BAD_REQUEST, message)),
            };
            let config = aidp_gateway_sessions::provider_config_file::config_file()
                .and_then(|file| {
                    aidp_gateway_sessions::provider_config_file::load_document(&file).ok()
                })
                .unwrap_or_default();
            let roots = crate::github_repos::clone_roots(&config, app.projects.parent_roots());
            let plan = match crate::github_repos::plan_clone(&roots, name) {
                Ok(plan) => plan,
                Err(message) => return Ok(err(STATUS_BAD_REQUEST, message)),
            };
            if !plan.already_cloned {
                crate::github_repos::clone_repo(repo, &plan.dest)?;
            }
            saved(app.projects.try_add(&plan.dest.to_string_lossy()))
        }
        (Method::Get, ["github", "repos"]) => Reply::Json(
            STATUS_OK,
            json!(crate::github_repos::list_repos(&app.projects.list())?),
        ),
        (Method::Post, ["projects", "import"]) => {
            let asked: ImportProjectsRequest = match parse_body_or_default(body) {
                Ok(asked) => asked,
                Err(error) => return Ok(api_err(error)),
            };
            match app.projects.try_import(asked.projects) {
                Ok(imported) => Reply::Json(STATUS_OK, json!({ "imported": imported })),
                Err(error) => store_failure(error),
            }
        }
        (Method::Get, ["projects", id]) => match app.projects.get(id) {
            Some(p) => Reply::Json(STATUS_OK, json!(p)),
            None => err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND),
        },
        (
            Method::Get,
            ["projects", id, aidp_gateway_base::routes::EXTERNAL_SESSIONS_SEGMENT]
            | ["projects", id, aidp_gateway_base::routes::CLAUDE_SESSIONS_SEGMENT],
        ) => match app.projects.get(id) {
            Some(project) => list_claude_sessions(
                &app.sessions,
                &project.path,
                app.vault_root.as_deref(),
                &app.state_dir,
            ),
            None => err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND),
        },
        (Method::Put | Method::Patch, ["projects", id]) => {
            let new_path = body.get("path");
            if new_path.is_some_and(|value| !value.is_string()) {
                return Ok(err(STATUS_BAD_REQUEST, "path must be a string"));
            }
            let checkout = body.get("testCheckout");
            if checkout.is_some_and(|value| !value.is_null() && !value.is_string()) {
                return Ok(err(
                    STATUS_BAD_REQUEST,
                    "testCheckout must be a string or null",
                ));
            }
            let mut updated = app.projects.get(id);
            if let Some(path) = new_path.and_then(Value::as_str) {
                match app.projects.set_path(id, path) {
                    Ok(project) => updated = project,
                    Err(error) => return Ok(path_failure(error)),
                }
            }
            if let Some(value) = checkout {
                match app.projects.set_test_checkout(id, value.as_str()) {
                    Ok(project) => updated = project,
                    Err(error) => return Ok(path_failure(error)),
                }
            }
            match updated {
                Some(project) => Reply::Json(STATUS_OK, json!(project)),
                None => err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND),
            }
        }
        (Method::Delete, ["projects", id]) => match app.projects.try_remove(id) {
            Ok(true) => ok(),
            Ok(false) => err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND),
            Err(error) => store_failure(error),
        },

        (Method::Get, ["github", "asset"]) => {
            let Some(raw) = qs("url") else {
                return Ok(err(STATUS_BAD_REQUEST, "url is required"));
            };
            let url = match aidp_integrations::github_asset::allowed_asset_url(&raw) {
                Ok(url) => url,
                Err(message) => return Ok(err(STATUS_BAD_REQUEST, message)),
            };
            let url = if aidp_integrations::github_asset::is_attachment(&url) {
                let repo = match aidp_integrations::github_asset::checked_repo(
                    qs(QUERY_REPO).as_deref(),
                ) {
                    Ok(repo) => repo.to_string(),
                    Err(message) => return Ok(err(STATUS_BAD_REQUEST, message)),
                };
                match aidp_integrations::github_asset::signed_attachment_url(
                    &url,
                    &repo,
                    &aidp_integrations::gh_runner::OsGhRunner::new(),
                ) {
                    Ok(signed) => signed,
                    Err(message) => return Ok(err(ApiStatus::Upstream.status(), message)),
                }
            } else {
                url
            };
            let token = if aidp_integrations::github_asset::needs_token(&url) {
                aidp_integrations::github_asset::gh_token().ok()
            } else {
                None
            };
            match aidp_integrations::github_asset::fetch_asset(&url, token.as_deref()) {
                Ok(asset) => Reply::Asset(asset),
                Err(message) => err(ApiStatus::Upstream.status(), message),
            }
        }
        (Method::Get, ["github", "rate-limit"]) => {
            let refresh = flag_param(q, QUERY_REFRESH, false);
            match app.github_rate_limit.get(refresh) {
                Ok(limits) => Reply::Json(STATUS_OK, serde_json::to_value(limits)?),
                Err(message) => err(ApiStatus::Upstream.status(), message),
            }
        }
        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}

fn store_failure(error: StoreError) -> Reply {
    api_err(anyhow::Error::new(CarriedError::new(error)))
}

fn path_failure(error: ProjectPathError) -> Reply {
    match error {
        ProjectPathError::Refused(message) => err(STATUS_BAD_REQUEST, message),
        ProjectPathError::Store(error) => store_failure(error),
    }
}

fn saved<T: serde::Serialize>(outcome: Result<T, StoreError>) -> Reply {
    match outcome {
        Ok(value) => Reply::Json(STATUS_OK, json!(value)),
        Err(error) => store_failure(error),
    }
}

/// The transcripts the registered providers recorded for a project path, per provider newest first.
pub(super) fn list_claude_sessions(
    sessions: &SessionManager,
    project_path: &str,
    vault: Option<&Path>,
    state_dir: &Path,
) -> Reply {
    if crate::session_visibility::hidden_session_cwd(project_path, vault) {
        return Reply::Json(STATUS_OK, json!([]));
    }
    match super::sessions::external_sessions(
        sessions,
        state_dir,
        |provider, owned| provider.list_external_sessions(project_path, owned),
        |session| session.id.as_str(),
    ) {
        Ok(listed) => Reply::Json(STATUS_OK, tag_provider(listed)),
        Err(error) => api_err(error),
    }
}
