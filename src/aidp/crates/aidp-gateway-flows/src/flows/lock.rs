//! One writer per workspace; the lock is shared with session admission.

use crate::worktrees::{worktree_path, Workspace, WorkspaceKind};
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

pub use crate::models::workspace_lock::WorkspaceLock;
pub use crate::models::{LocalLock, SessionLock, WorkspaceGuard};
