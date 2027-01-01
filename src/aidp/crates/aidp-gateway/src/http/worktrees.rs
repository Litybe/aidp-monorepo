//! Worktrees and branches.

use super::*;
use crate::models::constants::routes::QUERY_PATH;
use crate::models::worktree_key_request::WorktreeKeyRequest;
use crate::models::worktree_remove_response::WorktreeRemoveResponse;
use aidp_tickets::models::enums::ticket_error::TicketError;

/// `git status` processes run at once for one listing.
const MAX_PARALLEL_STATES: usize = 8;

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
        (Method::Get, ["worktrees"]) => {
            let _store = ticket_store_or_503!(app);
            Reply::Json(STATUS_OK, cached_worktrees(app, qs(QUERY_PROJECT))?)
        }
        (Method::Get, ["git", "branches"]) => {
            let Some(path) = qs(QUERY_PATH) else {
                return Ok(err(STATUS_BAD_REQUEST, PATH_REQUIRED_MESSAGE));
            };
            let listing = aidp_gateway_sessions::worktrees::list_branches(
                &*aidp_core::host_runner::current(),
                Path::new(&path),
            );
            Reply::Json(STATUS_OK, serde_json::to_value(&listing)?)
        }
        (Method::Post, ["worktrees", "create"]) => {
            app.route_caches.worktrees.clear();
            let request: aidp_gateway_base::models::worktree_create_request::WorktreeCreateRequest =
                match parse_body(body) {
                    Ok(request) => request,
                    Err(error) => return Ok(api_err(error)),
                };
            if let Some(pr) = request.pr.clone() {
                pr_reply(crate::pr_fix::create_pr_worktree(app, &request, &pr))
            } else {
                match app.sessions.default_provider() {
                    Err(error) => api_err(ApiError {
                        status: ApiStatus::Config,
                        message: error.to_string(),
                    }),
                    Ok(provider) => match aidp_gateway_sessions::worktrees::create_branch_worktree(
                        &*aidp_core::host_runner::current(),
                        &request,
                        provider.workspace_dir().as_deref(),
                    ) {
                        Ok(response) => Reply::Json(STATUS_OK, serde_json::to_value(&response)?),
                        Err(message) => err(STATUS_BAD_REQUEST, message),
                    },
                }
            }
        }
        (Method::Post, ["worktrees", "ensure"]) => {
            let store = ticket_store_or_503!(app);
            let ensured = worktree_key(body).and_then(|key| ensure_worktree(app, &store, &key));
            app.route_caches.worktrees.clear();
            match ensured {
                Ok(response) => Reply::Json(STATUS_OK, serde_json::to_value(&response)?),
                Err(error) => api_err(error),
            }
        }
        (Method::Post, ["worktrees", "remove"]) => {
            app.route_caches.worktrees.clear();
            let store = ticket_store_or_503!(app);
            match worktree_key(body).and_then(|key| remove_ticket_worktree(app, &store, &key)) {
                Ok(response) => Reply::Json(STATUS_OK, serde_json::to_value(&response)?),
                Err(error) => api_err(error),
            }
        }
        (Method::Post, ["worktrees", "prune"]) => {
            app.route_caches.worktrees.clear();
            let _store = ticket_store_or_503!(app);
            let sweep = app.dispatcher.sweep_worktrees();
            Reply::Json(STATUS_OK, serde_json::to_value(&sweep)?)
        }
        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}

/// One row of `GET /api/worktrees`.
#[derive(Serialize, Clone)]
pub(super) struct WorktreeRow {
    key: String,
    project: String,
    path: String,
    branch: Option<String>,
    exists: bool,
    modified: usize,
    prunable: bool,
}

/// `GET /api/worktrees`: the worktrees under `<vault>/Pipelines`, optionally of one project.
/// `prunable` is true when the owning ticket is done, cancelled or unknown.
pub(super) fn list_worktrees(
    projects: &[Project],
    store: &TicketStore,
    project_filter: Option<&str>,
) -> Result<Vec<WorktreeRow>, TicketError> {
    let runner = aidp_core::host_runner::current();
    let runner = &*runner;
    let mut listed = Vec::new();
    for project in projects {
        if project_filter.is_some_and(|wanted| wanted != project.id) {
            continue;
        }
        for entry in aidp_gateway_sessions::worktrees::list(
            runner,
            Path::new(&project.path),
            store.vault_root(),
        ) {
            if let Some(key) = aidp_gateway_sessions::worktrees::worktree_owner(&entry.path) {
                listed.push((project, key, entry));
            }
        }
    }
    let held_keys: Vec<String> = listed.iter().map(|(_, key, _)| key.clone()).collect();
    let statuses = store.statuses_of(&held_keys)?;
    let listed = listed
        .into_iter()
        .map(|found| (found.2.path.clone(), found))
        .collect();
    Ok(read_in_batches(
        listed,
        MAX_PARALLEL_STATES,
        |path, (project, key, entry)| {
            let prunable = statuses.get(&key).is_none_or(|status| status.is_finished());
            let (exists, modified) = aidp_gateway_sessions::worktrees::state_of(runner, path);
            WorktreeRow {
                key,
                project: project.id.clone(),
                path: path.display().to_string(),
                branch: entry.branch,
                exists,
                modified,
                prunable,
            }
        },
    ))
}

/// `read` on every item, at most `width` threads at a time, in order; one that panics is left out.
fn read_in_batches<T: Send, R: Send>(
    items: Vec<(std::path::PathBuf, T)>,
    width: usize,
    read: impl Fn(&Path, T) -> R + Sync,
) -> Vec<R> {
    let read = &read;
    let mut found = Vec::with_capacity(items.len());
    let mut pending = items.into_iter();
    loop {
        let batch: Vec<_> = pending.by_ref().take(width).collect();
        if batch.is_empty() {
            return found;
        }
        std::thread::scope(|scope| {
            let workers: Vec<_> = batch
                .into_iter()
                .map(|(path, item)| {
                    let at = path.clone();
                    (at, scope.spawn(move || read(&path, item)))
                })
                .collect();
            for (path, worker) in workers {
                match worker.join() {
                    Ok(row) => found.push(row),
                    Err(_) => tracing::warn!(path = %path.display(), "worktree state not read"),
                }
            }
        });
    }
}

/// `list_worktrees` answered from the stale-while-revalidate cache of the app.
pub(super) fn cached_worktrees(app: &App, project_filter: Option<String>) -> anyhow::Result<Value> {
    let projects = app.projects.list();
    let vault = app.vault_root.clone().unwrap_or_default();
    let slot = project_filter.clone().unwrap_or_default();
    app.route_caches.worktrees.get(slot, move || {
        let store = TicketStore::open(&vault)?;
        Ok(json!(list_worktrees(
            &projects,
            &store,
            project_filter.as_deref()
        )?))
    })
}

pub(super) fn remove_error(error: aidp_gateway_sessions::worktrees::RemoveError) -> ApiError {
    let status = match error {
        aidp_gateway_sessions::worktrees::RemoveError::InvalidKey(_) => ApiStatus::BadRequest,
        aidp_gateway_sessions::worktrees::RemoveError::Git(_) => ApiStatus::Upstream,
        aidp_gateway_sessions::worktrees::RemoveError::Locked { .. }
        | aidp_gateway_sessions::worktrees::RemoveError::Dirty { .. }
        | aidp_gateway_sessions::worktrees::RemoveError::Stale { .. } => ApiStatus::Conflict,
    };
    ApiError {
        status,
        message: error.to_string(),
    }
}

/// `POST /api/worktrees/remove`: commits unsaved work on the branch, then deletes the worktree.
pub(super) fn remove_ticket_worktree(
    app: &App,
    store: &TicketStore,
    key: &str,
) -> Result<WorktreeRemoveResponse, ApiError> {
    let (project, repo) = ticket_project(app, store, key)?;
    let path = aidp_gateway_sessions::worktrees::worktree_path(store.vault_root(), &repo, key);
    if !path.exists() {
        return Ok(WorktreeRemoveResponse {
            removed: false,
            salvaged_ref: None,
        });
    }
    aidp_gateway_sessions::worktrees::remove(
        &*aidp_core::host_runner::current(),
        &thread::sleep,
        Path::new(&project.path),
        &path,
        key,
        &app.sessions.workspace_dirs(),
    )
    .map_err(remove_error)?;
    Ok(WorktreeRemoveResponse {
        removed: true,
        salvaged_ref: None,
    })
}

/// Reads the ticket key of a worktree route body.
pub(super) fn worktree_key(body: Value) -> Result<String, ApiError> {
    parse_body::<WorktreeKeyRequest>(body).map(|request| request.key)
}

#[cfg(test)]
#[path = "../../tests/unit/http_worktrees_tests.rs"]
mod tests;
