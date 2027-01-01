use crate::models::token_breakdown::TokenBreakdown;
use serde::Serialize;

/// One stage of `aidp cost show`.
#[derive(Serialize)]
pub struct CostStageRow {
    pub cost_usd: Option<f64>,
    pub model: Option<String>,
    pub source: &'static str,
    pub stage: String,
    pub tokens: Option<TokenBreakdown>,
}
