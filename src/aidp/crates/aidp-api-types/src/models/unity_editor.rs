use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The editor process of a project.
#[derive(Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct UnityEditor {
    pub running: bool,
    pub pid: Option<u32>,
    pub project_path: String,
    /// The heartbeat file as the playtest package wrote it, `null` when there is none.
    pub heartbeat: Value,
}
