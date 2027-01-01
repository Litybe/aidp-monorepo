use crate::models::token_breakdown::TokenBreakdown;
use serde::Serialize;

/// One model of `aidp cost show`.
#[derive(Serialize)]
pub struct CostModelRow {
    pub cost_usd: Option<f64>,
    pub model: String,
    pub tokens: TokenBreakdown,
}
