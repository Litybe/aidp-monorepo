//! One writer per workspace; the lock is shared with session admission.

use aidp_gateway_base::models::{enums::workspace_kind::WorkspaceKind, workspace::Workspace};
use aidp_gateway_sessions::worktrees::worktree_path;
use std::path::Path;

/// Admission key of the worktree of ticket `key`, the same key sessions use.
pub fn workspace_key(vault: &Path, repo: &str, key: &str) -> String {
    Workspace {
        kind: WorkspaceKind::Ticket,
        path: worktree_path(vault, repo, key),
        branch: None,
        name: None,
    }
    .key()
}
