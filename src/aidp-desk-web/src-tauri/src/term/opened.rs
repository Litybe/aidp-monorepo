use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub(super) id: u32,
    /// Daemon answer of `POST /terminals` (id, provider session id...).
    pub(super) remote: Value,
}
