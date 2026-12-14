use super::unity_console_entry::UnityConsoleEntry;
use serde::{Deserialize, Serialize};

/// Body of `GET /api/unity/console`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct UnityConsoleResponse {
    pub project: String,
    pub editor_log_path: Option<String>,
    pub entries: Vec<UnityConsoleEntry>,
}
