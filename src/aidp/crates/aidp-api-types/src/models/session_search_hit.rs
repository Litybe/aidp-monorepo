use crate::models::enums::session_search_role::SessionSearchRole;
use serde::{Deserialize, Serialize};

/// One matching excerpt inside a session transcript.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SessionSearchHit {
    pub role: SessionSearchRole,
    pub excerpt: String,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub timestamp_ms: Option<i64>,
}
