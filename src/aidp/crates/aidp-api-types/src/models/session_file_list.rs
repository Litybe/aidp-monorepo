use serde::{Deserialize, Serialize};

/// Bounded relative file listing of a session workspace (`GET /api/sessions/:id/files/list`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionFileList {
    pub files: Vec<String>,
    pub truncated: bool,
}
