use aidp_tickets::dispatcher_state::SkippedEntry;
use serde::Serialize;
use serde_json::Value;

/// What a tick or a forced launch did; also the `dispatcher.tick` payload.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DispatchReport {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_error: Option<String>,
    pub launched: Vec<String>,
    pub skipped: Vec<SkippedEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slots_used: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slots_max: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tickets_synced: Option<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}
