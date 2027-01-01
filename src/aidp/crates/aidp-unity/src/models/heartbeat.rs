use super::enums::HeartbeatState;
use serde::Deserialize;

/// The editor heartbeat file; every field may be absent.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Heartbeat {
    pub at: Option<String>,
    pub state: Option<HeartbeatState>,
    pub stale_after_seconds: Option<i64>,
}
