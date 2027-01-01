use crate::models::current_gate::CurrentGate;
use crate::models::run_stage_view::RunStageView;
use serde::Serialize;

/// A run as `GET /api/sessions/:id/run` serves it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunView {
    pub current_gate: Option<CurrentGate>,
    pub done_count: usize,
    pub feature: Option<String>,
    pub pipeline_id: String,
    pub repo: Option<String>,
    pub run_dir: String,
    pub run_id: String,
    pub stage_count: usize,
    pub stages: Vec<RunStageView>,
    pub started_at: String,
    pub status: &'static str,
    pub workflow_run_id: Option<String>,
    pub workspace_root: String,
}

#[cfg(test)]
#[path = "../../tests/unit/run_view_tests.rs"]
mod tests;
