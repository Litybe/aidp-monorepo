use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The verdict of the latest playtest result; `id` and `passed` are the result's own values.
#[derive(Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct UnityPlaytest {
    pub id: Value,
    pub passed: Value,
    pub finished_at: String,
}
