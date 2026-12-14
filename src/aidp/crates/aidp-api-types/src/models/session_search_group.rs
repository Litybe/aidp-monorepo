use crate::models::session_search_hit::SessionSearchHit;
use serde::{Deserialize, Serialize};

/// Search hits grouped under a single session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionSearchGroup {
    pub session_id: String,
    pub daemon_id: Option<String>,
    pub origin: String,
    pub title: String,
    pub status: String,
    pub provider: String,
    pub model: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub cwd: String,
    pub modified: String,
    pub message_count: u32,
    pub hit_count: u32,
    pub hits: Vec<SessionSearchHit>,
}
