use serde::Deserialize;
use serde_json::Value;

/// The session of a `session/new`, `session/load` or config reply, or of a load request.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpSessionResult {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub session_id: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub config_options: Value,
}
