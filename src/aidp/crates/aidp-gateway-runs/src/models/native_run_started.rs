use serde::{Deserialize, Serialize};

/// Answer of `POST /api/runs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeRunStarted {
    pub run_id: String,
}
