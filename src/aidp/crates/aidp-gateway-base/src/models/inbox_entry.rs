use serde::{Deserialize, Serialize};

use crate::models::enums::{inbox_action::InboxAction, inbox_kind::InboxKind};

/// One actionable item of the inbox.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct InboxEntry {
    pub kind: InboxKind,
    pub action: InboxAction,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_name: Option<String>,
    /// ISO-8601, the instant this entry became relevant. Used for tie-breaking.
    pub at: String,
    /// 0 = most urgent. Serialized so the viewer can group without re-deriving.
    pub urgency: u8,
}
