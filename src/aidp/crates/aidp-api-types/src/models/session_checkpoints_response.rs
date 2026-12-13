use super::session_checkpoint::SessionCheckpoint;
use serde::{Deserialize, Serialize};

/// Checkpoints and rewind capability for one session (`GET /api/sessions/:id/checkpoints`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionCheckpointsResponse {
    pub can_rewind: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_reason: Option<String>,
    pub provider_supports_conversation_rewind: bool,
    pub can_fork: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fork_blocked_reason: Option<String>,
    pub checkpoints: Vec<SessionCheckpoint>,
}
