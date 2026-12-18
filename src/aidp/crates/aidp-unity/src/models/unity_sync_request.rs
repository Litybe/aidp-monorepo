use super::constants::sync::{DEFAULT_BASE_BRANCH, DEFAULT_REFRESH_TIMEOUT_SECONDS};
use super::enums::UnitySyncMode;
use std::path::PathBuf;

/// What `sync_project` needs: the checkout, the mode, the target ref and the base branch.
#[derive(Debug, Clone)]
pub struct UnitySyncRequest {
    pub project: PathBuf,
    pub mode: UnitySyncMode,
    pub target_ref: Option<String>,
    pub base_branch: String,
    pub refresh_timeout_seconds: u64,
}

impl UnitySyncRequest {
    pub fn new(project: PathBuf, mode: UnitySyncMode) -> Self {
        UnitySyncRequest {
            project,
            mode,
            target_ref: None,
            base_branch: DEFAULT_BASE_BRANCH.to_string(),
            refresh_timeout_seconds: DEFAULT_REFRESH_TIMEOUT_SECONDS,
        }
    }
}
