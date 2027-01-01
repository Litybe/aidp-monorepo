use super::usage_message::UsageMessage;
use serde::Deserialize;

/// One transcript line read for its usage, with the session and timestamp it carries.
#[derive(Deserialize)]
pub struct UsageLine {
    #[serde(default)]
    #[serde(rename = "sessionId")]
    pub session_id: Option<String>,
    #[serde(default)]
    pub timestamp: Option<String>,
    #[serde(default)]
    pub message: Option<UsageMessage>,
}
