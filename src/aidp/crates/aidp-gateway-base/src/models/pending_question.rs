use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PendingQuestion {
    pub tool_use_id: String,
    pub questions: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_request_id: Option<String>,
    /// The request of an `AskUserQuestion` asked through the permission channel: its answers reply to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control_request_id: Option<String>,
}
