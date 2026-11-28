use crate::models::enums::remote_session_status::RemoteSessionStatus;
use serde::Serialize;

/// One `claude remote-control` server the daemon spawned.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSession {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub cwd: String,
    pub name: String,
    pub status: RemoteSessionStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub started_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
