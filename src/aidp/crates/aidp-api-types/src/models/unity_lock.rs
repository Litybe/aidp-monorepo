use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The editor lock of a project.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct UnityLock {
    pub held: bool,
    pub holder: Option<Value>,
    pub waiting: Vec<String>,
}
