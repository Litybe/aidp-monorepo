use serde::{Deserialize, Serialize};

/// What the editor says it is doing in its heartbeat file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HeartbeatState {
    Idle,
    Quitting,
    #[serde(untagged)]
    Other(String),
}
