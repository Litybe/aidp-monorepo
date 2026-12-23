//! Projects and the GitHub repositories they come from.

use super::*;

/// Body field of `PUT /api/projects/:id`: the test checkout (`null` or blank clears it).
pub(super) const BODY_TEST_CHECKOUT: &str = "testCheckout";
pub(super) const TEST_CHECKOUT_NOT_STRING: &str = "testCheckout must be a string or null";
pub(super) const BODY_PATH: &str = "path";
pub(super) const PATH_NOT_STRING: &str = "path must be a string";
/// Segment of `POST /api/projects/discover`.
pub(super) const DISCOVER_SEGMENT: &str = "discover";
/// Body key listing the folders `discover` scans; the parents of the registered checkouts when absent.
pub(super) const BODY_ROOTS: &str = "roots";
pub(super) const QUERY_URL: &str = "url";
pub(super) const ASSET_URL_MESSAGE: &str = "url is required";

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
            let path = body["path"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow!(PATH_REQUIRED_MESSAGE))?;
            Reply::Json(STATUS_OK, json!(app.projects.add(path)))
        }
        (Method::Post, ["projects", DISCOVER_SEGMENT]) => {
            let requested: Vec<PathBuf> = body[BODY_ROOTS]
                .as_array()
                .map(|roots| {
                    roots
                        .iter()
                        .filter_map(Value::as_str)
                        .map(PathBuf::from)
                        .collect()
                })
                .unwrap_or_default();
            let roots = if requested.is_empty() {
                app.projects.parent_roots()
            } else {
                requested
            };
            let vault =
                (!app.vault_root.as_os_str().is_empty()).then_some(app.vault_root.as_path());
            Reply::Json(STATUS_OK, json!(app.projects.discover(&roots, vault)))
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
            let config = crate::provider_config_file::config_file()
                .and_then(|file| crate::provider_config_file::load_document(&file).ok())
                .unwrap_or_default();
            let roots = crate::github_repos::clone_roots(&config, app.projects.parent_roots());
            let plan = match crate::github_repos::plan_clone(&roots, name) {
                Ok(plan) => plan,
                Err(message) => return Ok(err(STATUS_BAD_REQUEST, message)),
            };
            if !plan.already_cloned {
                crate::github_repos::clone_repo(repo, &plan.dest)?;
            }
            Reply::Json(
                STATUS_OK,
                json!(app.projects.add(&plan.dest.to_string_lossy())),
            )
        }
        (Method::Get, ["github", "repos"]) => Reply::Json(
            STATUS_OK,
            json!(crate::github_repos::list_repos(&app.projects.list())?),
        ),
        (Method::Post, ["projects", "import"]) => {
            let list: Vec<Project> =
                serde_json::from_value(body["projects"].clone()).unwrap_or_default();
            Reply::Json(STATUS_OK, json!({ "imported": app.projects.import(list) }))
        }
        (Method::Get, ["projects", id]) => match app.projects.get(id) {
            Some(p) => Reply::Json(STATUS_OK, json!(p)),
            None => err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND),
        },
        (
            Method::Get,
            ["projects", id, crate::routes::EXTERNAL_SESSIONS_SEGMENT]
            | ["projects", id, crate::routes::CLAUDE_SESSIONS_SEGMENT],
        ) => match app.projects.get(id) {
            Some(project) => list_claude_sessions(
                &app.sessions,
                &project.path,
                &app.vault_root,
                &app.state_dir,
            ),
            None => err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND),
        },
        (Method::Put | Method::Patch, ["projects", id]) => {
            let new_path = body.get(BODY_PATH);
            if new_path.is_some_and(|value| !value.is_string()) {
                return Ok(err(STATUS_BAD_REQUEST, PATH_NOT_STRING));
            }
            let checkout = body.get(BODY_TEST_CHECKOUT);
            if checkout.is_some_and(|value| !value.is_null() && !value.is_string()) {
                return Ok(err(STATUS_BAD_REQUEST, TEST_CHECKOUT_NOT_STRING));
            }
            let mut updated = app.projects.get(id);
            if let Some(path) = new_path.and_then(Value::as_str) {
                match app.projects.set_path(id, path) {
                    Ok(project) => updated = project,
                    Err(message) => return Ok(err(STATUS_BAD_REQUEST, message)),
                }
            }
            if let Some(value) = checkout {
                match app.projects.set_test_checkout(id, value.as_str()) {
                    Ok(project) => updated = project,
                    Err(message) => return Ok(err(STATUS_BAD_REQUEST, message)),
                }
            }
            match updated {
                Some(project) => Reply::Json(STATUS_OK, json!(project)),
                None => err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND),
            }
        }
        (Method::Delete, ["projects", id]) => {
            if app.projects.remove(id) {
                ok()
            } else {
                err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND)
            }
        }

        (Method::Get, ["github", "asset"]) => {
            let Some(raw) = qs(QUERY_URL) else {
                return Ok(err(STATUS_BAD_REQUEST, ASSET_URL_MESSAGE));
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
                    &aidp_integrations::squad::OsGhRunner,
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
            let refresh = qs(QUERY_REFRESH).as_deref() == Some(QUERY_REFRESH_ON);
            match app.github_rate_limit.get(refresh) {
                Ok(limits) => Reply::Json(STATUS_OK, serde_json::to_value(limits)?),
                Err(message) => err(ApiStatus::Upstream.status(), message),
            }
        }
        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}

/// The transcripts the registered providers recorded for a project path, per provider newest first.
pub(super) fn list_claude_sessions(
    sessions: &SessionManager,
    project_path: &str,
    vault: &Path,
    state_dir: &Path,
) -> Reply {
    if crate::session_visibility::hidden_session_cwd(project_path, vault) {
        return Reply::Json(STATUS_OK, json!([]));
    }
    if aidp_util::paths::home_dir().is_none() {
        return api_err(ApiError {
            status: ApiStatus::Config,
            message: HOME_NOT_FOUND.to_string(),
        });
    }
    let providers = sessions.providers();
    let rows = provider_rows(&providers, state_dir);
    let listed: Vec<_> = providers
        .iter()
        .zip(&rows)
        .flat_map(|(provider, (_, owned))| {
            provider
                .list_external_sessions(project_path, owned)
                .into_iter()
                .map(|session| (provider.id().to_string(), session))
        })
        .collect();
    let listed = crate::owned_sessions::keep_owners(
        listed,
        |session| session.id.as_str(),
        &crate::owned_sessions::owner_pairs(&rows),
    );
    Reply::Json(STATUS_OK, tag_provider(listed))
}
