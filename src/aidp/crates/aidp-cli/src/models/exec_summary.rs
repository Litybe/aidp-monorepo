use aidp_core::models::enums::run_status::RunStatus;
use serde::Serialize;

/// Final summary printed by `aidp run exec --foreground`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecSummary {
    pub run_id: String,
    pub status: RunStatus,
    pub reason: Option<String>,
}
