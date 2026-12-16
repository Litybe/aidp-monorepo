use serde::{Deserialize, Serialize};

/// `updates/last-error.json`: why the last install failed, written by the launcher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateLastError {
    pub version: String,
    pub error: String,
}
