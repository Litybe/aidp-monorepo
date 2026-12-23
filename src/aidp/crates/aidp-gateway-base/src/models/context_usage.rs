use serde::{Deserialize, Serialize};

/// How full a session's context window is, from its latest assistant message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextUsage {
    pub tokens: u64,
    pub window: u64,
    pub percent: f64,
    #[serde(default)]
    pub compactions: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_compacted_at: Option<i64>,
}
