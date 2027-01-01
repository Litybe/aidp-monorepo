use serde::Serialize;

/// One stage of a [`RunView`](crate::models::run_view::RunView).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStageView {
    pub duration_ms: Option<u64>,
    pub ended_at: Option<String>,
    pub name: String,
    pub stage_dir: String,
    pub started_at: Option<String>,
    pub status: &'static str,
    pub tokens_used: Option<u64>,
}
