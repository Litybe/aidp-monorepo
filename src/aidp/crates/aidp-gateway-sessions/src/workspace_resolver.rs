//! Resolves a [`WorkspaceRequest`] to a directory before the admission lock is taken.
//! Every git call goes through [`ProcessRunner`] so tests can script it.

use std::path::{Component, Path, PathBuf};

use aidp_core::process_runner::ProcessRunner;
use aidp_core::safe_name;

use crate::worktrees;
use aidp_gateway_base::models::enums::api_status::ApiStatus;
use aidp_gateway_base::models::{
    api_error::ApiError, project_ref::ProjectRef, workspace_request::WorkspaceRequest,
};
use aidp_gateway_base::models::{enums::workspace_kind::WorkspaceKind, workspace::Workspace};

/// Longest scratch name accepted, in characters.
pub const SCRATCH_NAME_MAX_LEN: usize = 41;

const NO_VAULT_MESSAGE: &str = "no vault configured: ticket and scratch workspaces need one";

fn failure(status: ApiStatus, message: impl Into<String>) -> ApiError {
    ApiError {
        status,
        message: message.into(),
    }
}

/// True for `^[a-z0-9][a-z0-9-]{0,40}$`.
pub fn is_valid_scratch_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    name.len() <= SCRATCH_NAME_MAX_LEN
        && (first.is_ascii_lowercase() || first.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Roots session files may be served from: every project path, the vault, the worktrees root and
/// the Hermes scratch folder, where agents write the pages and images they show.
pub fn image_base_roots(project_paths: &[PathBuf], vault: Option<&Path>) -> Vec<PathBuf> {
    project_paths
        .iter()
        .cloned()
        .chain(vault.map(Path::to_path_buf))
        .chain(vault.map(aidp_core::vault::worktrees_root))
        .chain(aidp_gateway_base::hermes_home::scratch_dir())
        .collect()
}

/// True when `path` is `root` or lies under it, whatever the verbatim (`\\?\`) spelling of either.
pub fn is_inside_root(path: &str, root: &str) -> bool {
    aidp_util::paths::path_under(
        &aidp_util::paths::plain_path_str(path),
        &aidp_util::paths::plain_path_str(root),
    )
    .is_some()
}

/// Canonical directory of `raw` when it is absolute, free of `..` and existing.
pub fn check_path(raw: &str) -> Result<PathBuf, ApiError> {
    let path = Path::new(raw);
    if !path.is_absolute() {
        return Err(failure(
            ApiStatus::BadRequest,
            "workspace path must be absolute",
        ));
    }
    if path.components().any(|part| part == Component::ParentDir) {
        return Err(failure(
            ApiStatus::Forbidden,
            "workspace path must not contain `..`",
        ));
    }
    std::fs::canonicalize(path)
        .ok()
        .filter(|resolved| resolved.is_dir())
        .map(|resolved| aidp_util::paths::plain_path(&resolved))
        .ok_or_else(|| {
            failure(
                ApiStatus::BadRequest,
                "workspace path is not an existing directory",
            )
        })
}

fn resolve_ticket(
    runner: &dyn ProcessRunner,
    key: &str,
    project: &ProjectRef,
    vault: Option<&Path>,
) -> Result<Workspace, ApiError> {
    safe_name::check("ticket", key)
        .map_err(|error| failure(ApiStatus::BadRequest, error.to_string()))?;
    let vault = vault.ok_or_else(|| failure(ApiStatus::Config, NO_VAULT_MESSAGE))?;
    worktrees::existing_for_branch(
        runner,
        &project.path,
        vault,
        &project.repo,
        &worktrees::branch_for(key),
    )
    .ok_or_else(|| {
        failure(
            ApiStatus::Conflict,
            format!("no worktree exists for ticket {key}"),
        )
    })
}

fn resolve_scratch(
    runner: &dyn ProcessRunner,
    name: &str,
    project: &ProjectRef,
    vault: Option<&Path>,
) -> Result<Workspace, ApiError> {
    if !is_valid_scratch_name(name) {
        return Err(failure(
            ApiStatus::BadRequest,
            "scratch name must match ^[a-z0-9][a-z0-9-]{0,40}$",
        ));
    }
    let vault = vault.ok_or_else(|| failure(ApiStatus::Config, NO_VAULT_MESSAGE))?;
    worktrees::ensure_scratch(runner, &project.path, vault, &project.repo, name)
        .map(|ensured| ensured.workspace)
        .map_err(ApiError::from)
}

fn resolve_path(raw: &str) -> Result<Workspace, ApiError> {
    check_path(raw).map(|path| Workspace {
        kind: WorkspaceKind::Path,
        path,
        branch: None,
        name: None,
    })
}

/// The checkout of a project, as a workspace.
pub(crate) fn project_workspace(path: impl Into<PathBuf>) -> Workspace {
    Workspace {
        kind: WorkspaceKind::Project,
        path: path.into(),
        branch: None,
        name: None,
    }
}

/// Resolve a workspace request. Meant to run before the admission mutex is held.
pub fn resolve_workspace(
    runner: &dyn ProcessRunner,
    request: &WorkspaceRequest,
    project: &ProjectRef,
    vault: Option<&Path>,
) -> Result<Workspace, ApiError> {
    match request.kind {
        WorkspaceKind::Project => Ok(project_workspace(&project.path)),
        WorkspaceKind::Ticket => {
            let key = request.ticket.as_deref().ok_or_else(|| {
                failure(
                    ApiStatus::BadRequest,
                    "workspace kind ticket needs a ticket key",
                )
            })?;
            resolve_ticket(runner, key, project, vault)
        }
        WorkspaceKind::Scratch => {
            let name = request.name.as_deref().ok_or_else(|| {
                failure(ApiStatus::BadRequest, "workspace kind scratch needs a name")
            })?;
            resolve_scratch(runner, name, project, vault)
        }
        WorkspaceKind::Path => {
            let raw = request.path.as_deref().ok_or_else(|| {
                failure(ApiStatus::BadRequest, "workspace kind path needs a path")
            })?;
            resolve_path(raw)
        }
        WorkspaceKind::PrWorktree => Err(failure(
            ApiStatus::BadRequest,
            "workspace kind prworktree is created by the pr fix route only",
        )),
    }
}

#[cfg(test)]
#[path = "../tests/unit/workspace_resolver_tests.rs"]
mod tests;
