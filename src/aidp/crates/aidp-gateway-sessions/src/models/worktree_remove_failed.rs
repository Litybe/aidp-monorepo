use serde::Serialize;
use std::path::Path;

/// The data of a `worktree.remove_failed` event of a session workspace.
#[derive(Serialize)]
pub struct WorktreeRemoveFailed<'a> {
    pub attempts: u32,
    pub error: &'a str,
    pub key: &'a str,
    pub path: &'a Path,
}
