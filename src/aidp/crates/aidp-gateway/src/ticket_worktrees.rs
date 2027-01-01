//! Where the worktree of a ticket belongs, and its creation under the project's cap.

use crate::app_state::App;
use crate::models::worktree_ensure_response::WorktreeEnsureResponse;
use aidp_gateway_base::models::api_error::ApiError;
use aidp_gateway_base::models::enums::api_status::ApiStatus;
use aidp_gateway_sessions::models::ensure_request::EnsureRequest;
use aidp_gateway_sessions::projects::Project;
use aidp_tickets::store::TicketStore;
use std::path::Path;

/// The project of a ticket and the repo segment its worktrees live under.
pub(crate) fn ticket_project(
    app: &App,
    store: &TicketStore,
    key: &str,
) -> Result<(Project, String), ApiError> {
    let local = store.get(key).ok().map(|(ticket, _, _)| ticket.service);
    let external = app
        .flows
        .as_ref()
        .and_then(|engine| engine.get(key).ok())
        .and_then(|state| {
            aidp_gateway_flows::flows::ticket_snapshot::project_name(&state.ticket)
                .map(str::to_string)
        });
    let project_name = local.or(external).ok_or_else(|| ApiError {
        status: ApiStatus::NotFound,
        message: format!("no such ticket {key}"),
    })?;
    let project = app.projects.get(&project_name).ok_or_else(|| ApiError {
        status: ApiStatus::NotFound,
        message: format!("no project registered for the ticket {key}"),
    })?;
    let repo = aidp_core::vault::repo_segment(Path::new(&project.path));
    Ok((project, repo))
}

/// Worktrees the project holds under the vault that exist on disk.
fn held_worktrees(project: &Project, vault: &Path) -> usize {
    aidp_gateway_sessions::worktrees::list(
        &*aidp_core::host_runner::current(),
        Path::new(&project.path),
        vault,
    )
    .iter()
    .filter(|entry| {
        aidp_gateway_sessions::worktrees::worktree_owner(&entry.path).is_some()
            && entry.path.exists()
    })
    .count()
}

/// The local files a ticket worktree receives.
pub(crate) fn worktree_copy(app: &App) -> Result<Vec<String>, ApiError> {
    let provider = app.sessions.default_provider().map_err(|error| ApiError {
        status: ApiStatus::Config,
        message: error.to_string(),
    })?;
    Ok(aidp_gateway_sessions::worktrees::default_copy(
        provider.as_ref(),
    ))
}

/// `POST /api/worktrees/ensure`: creates or reuses the ticket worktree.
/// Past the project's `caps.worktrees` the reply asks the step to wait instead.
pub(crate) fn ensure_worktree(
    app: &App,
    store: &TicketStore,
    key: &str,
) -> Result<WorktreeEnsureResponse, ApiError> {
    let (project, repo) = ticket_project(app, store, key)?;
    let project_path = Path::new(&project.path);
    let vault = store.vault_root();
    let path = aidp_gateway_sessions::worktrees::worktree_path(vault, &repo, key);
    if !path.exists() {
        let config =
            aidp_integrations::flow_repo::load(project_path).map_err(|error| ApiError {
                status: ApiStatus::Config,
                message: error.to_string(),
            })?;
        if held_worktrees(&project, vault) >= config.caps.worktrees as usize {
            return Ok(WorktreeEnsureResponse {
                path: None,
                base_sha: None,
                reused: false,
                waiting_external: true,
                reason: Some("worktree_cap".to_string()),
            });
        }
    }
    let copy = worktree_copy(app)?;
    let base = aidp_gateway_sessions::worktrees::ticket_base(store, key);
    let request = EnsureRequest {
        project: project_path,
        vault,
        repo: &repo,
        key,
        copy: &copy,
        base: base.as_deref(),
    };
    let ensured = aidp_gateway_sessions::worktrees::ensure_based(
        &*aidp_core::host_runner::current(),
        &request,
    )
    .map_err(ApiError::from)?;
    let base_sha = aidp_gateway_sessions::worktrees::base_sha_from(
        &*aidp_core::host_runner::current(),
        project_path,
        &ensured.workspace.path,
        base.as_deref(),
    )
    .map_err(|message| ApiError {
        status: ApiStatus::Upstream,
        message,
    })?;
    Ok(WorktreeEnsureResponse {
        path: Some(ensured.workspace.path.display().to_string()),
        base_sha: Some(base_sha),
        reused: ensured.reused,
        waiting_external: false,
        reason: None,
    })
}
