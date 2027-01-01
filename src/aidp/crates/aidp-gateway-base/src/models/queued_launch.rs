use crate::models::enums::queue_reason::QueueReason;
use crate::models::origin::Origin;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct QueuedLaunch {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub engine: String,
    #[serde(default)]
    pub priority: i32,
    /// Always `queued`; tells a queue entry apart from a SessionRecord.
    pub status: String,
    pub queued_at: String,
    pub origin: Origin,
    /// Admission key of the workspace the launch waits for; `None` waits on the project id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_key: Option<String>,
    /// Why the launch waits: `workspace-busy`, `read-only-ceiling` or `global-ceiling`; absent on older entries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<QueueReason>,
    /// Raw start request replayed on dequeue; persisted, never exposed over HTTP.
    pub request: serde_json::Value,
}

impl QueuedLaunch {
    /// The key this launch waits on: its workspace key, else its project id.
    pub fn admission_key(&self) -> &str {
        self.workspace_key.as_deref().unwrap_or(&self.project_id)
    }

    /// The only shape HTTP routes return: the record minus `request` and `workspaceKey`.
    pub fn public(&self) -> Value {
        let mut value = json!(self);
        if let Some(object) = value.as_object_mut() {
            object.remove("request");
            object.remove("workspaceKey");
        }
        value
    }
}

#[cfg(test)]
#[path = "../../tests/unit/queued_launch_tests.rs"]
mod queued_launch_tests;
