use serde::{Deserialize, Serialize};

/// Result of `POST /api/sessions/:id/rewind`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RewindResponse {
    pub ok: bool,
    pub turn: u32,
    pub sha: String,
    pub conversation_rewound: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
