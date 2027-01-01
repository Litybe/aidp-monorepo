use crate::models::cost_model_row::CostModelRow;
use crate::models::cost_stage_row::CostStageRow;
use serde::Serialize;

/// The document `aidp cost show` prints.
#[derive(Serialize)]
pub struct CostReport {
    pub by_model: Vec<CostModelRow>,
    pub pricing_version: Option<String>,
    pub run_id: String,
    pub stages: Vec<CostStageRow>,
    pub total_source: &'static str,
    pub total_usd: Option<f64>,
}
