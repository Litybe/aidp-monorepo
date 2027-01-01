use crate::models::unity_editor::UnityEditor;
use crate::models::unity_lock::UnityLock;
use crate::models::unity_playtest::UnityPlaytest;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The body of `GET /api/unity/status`.
#[derive(Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct UnityStatus {
    pub project: String,
    pub editor: UnityEditor,
    pub lock: UnityLock,
    /// The latest compile gate result as written, `null` when there is none.
    pub last_compile: Value,
    pub last_playtest: Option<UnityPlaytest>,
}
