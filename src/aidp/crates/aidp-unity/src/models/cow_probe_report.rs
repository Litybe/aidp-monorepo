use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Result of the copy-on-write capability probe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CowProbeReport {
    pub ok: bool,
    pub dir: PathBuf,
    pub robocopy_exit: Option<i32>,
    pub refcount: Option<u64>,
    pub detail: Option<String>,
}
