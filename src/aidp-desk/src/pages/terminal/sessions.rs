//! Daemon session and worktree payloads used by the Sessions page.
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Worktree {
    pub key: String,
    pub project: String,
    pub path: String,
    pub branch: String,
}
