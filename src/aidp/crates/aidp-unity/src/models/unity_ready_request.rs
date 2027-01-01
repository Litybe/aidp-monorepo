use super::constants::heartbeat::HEARTBEAT_STALE_SECONDS;
use super::constants::ready::{DEFAULT_POLL_MILLIS, DEFAULT_READY_TIMEOUT_SECONDS};
use std::path::PathBuf;

/// What `ensure_ready` needs: the project, the branch to sit on and how to open the editor.
#[derive(Debug, Clone)]
pub struct UnityReadyRequest {
    pub project: PathBuf,
    pub branch: Option<String>,
    pub editor: Option<PathBuf>,
    pub open_if_closed: bool,
    pub timeout_seconds: u64,
    pub stale_seconds: i64,
    pub poll_millis: u64,
}

impl UnityReadyRequest {
    pub fn new(project: PathBuf) -> Self {
        UnityReadyRequest {
            project,
            branch: None,
            editor: None,
            open_if_closed: true,
            timeout_seconds: DEFAULT_READY_TIMEOUT_SECONDS,
            stale_seconds: HEARTBEAT_STALE_SECONDS,
            poll_millis: DEFAULT_POLL_MILLIS,
        }
    }
}
