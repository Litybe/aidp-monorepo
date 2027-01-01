use serde::{Deserialize, Serialize};

/// One capture; `path` is relative to the playtest results folder.
#[derive(Serialize, Deserialize)]
pub struct CaptureFile {
    pub path: String,
    pub size: u64,
    pub kind: String,
}
