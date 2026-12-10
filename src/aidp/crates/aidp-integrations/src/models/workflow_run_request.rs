//! What to dispatch, how long to wait and where to put the artifact.

use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct WorkflowRunRequest {
    pub workflow: String,
    pub repo: Option<String>,
    pub git_ref: Option<String>,
    pub inputs: Vec<String>,
    pub artifact: Option<String>,
    pub download_root: PathBuf,
    pub timeout: Duration,
    pub poll_interval: Duration,
}
