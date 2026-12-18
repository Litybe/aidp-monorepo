use serde_json::Value;

/// A permission request waiting for a reply: its request id as the host sees it and as the viewer sent it.
#[derive(Debug, Clone)]
pub struct PendingPermission {
    pub request_id: String,
    pub id: Value,
    pub allow_option_id: Option<String>,
    pub reject_option_id: Option<String>,
}
