use serde::Serialize;
use serde_json::Value;

/// One session with the tail of its events, as `aidp_session_get` answers.
#[derive(Serialize)]
pub struct SessionDetail {
    pub events: Vec<Value>,
    #[serde(rename = "eventsTotal")]
    pub events_total: usize,
    pub session: Value,
}
