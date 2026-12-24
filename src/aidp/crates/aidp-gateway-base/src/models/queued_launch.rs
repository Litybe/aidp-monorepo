use crate::models::enums::queue_reason::QueueReason;
use crate::models::Origin;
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

    /// The only shape HTTP routes return: the record minus `request`.
    pub fn public(&self) -> Value {
        let mut v = json!({
            "id": self.id,
            "projectId": self.project_id,
            "projectName": self.project_name,
            "engine": self.engine,
            "priority": self.priority,
            "status": self.status,
            "queuedAt": self.queued_at,
            "origin": self.origin,
        });
        let obj = v.as_object_mut().expect("object literal");
        if let Some(t) = &self.template_id {
            obj.insert("templateId".to_string(), json!(t));
        }
        if let Some(t) = &self.target {
            obj.insert("target".to_string(), json!(t));
        }
        if let Some(r) = &self.reason {
            obj.insert("reason".to_string(), json!(r));
        }
        v
    }
}
