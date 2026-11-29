use super::usage_root_message::UsageRootMessage;
use serde::Deserialize;

/// One line of a sub-agent transcript, with the session and timestamp it carries.
#[derive(Deserialize)]
pub struct UsageRootLine {
    #[serde(default)]
    #[serde(rename = "sessionId")]
    pub session_id: Option<String>,
    #[serde(default)]
    pub timestamp: Option<String>,
    #[serde(default)]
    pub message: Option<UsageRootMessage>,
}
