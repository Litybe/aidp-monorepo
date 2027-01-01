use crate::models::token_breakdown::TokenBreakdown;
use aidp_core::models::run_state::StageStatus;
use serde::Serialize;

/// One line of the routing ledger, numeric or categorical only; field order is the written order.
#[derive(Serialize)]
pub struct LedgerRow<'a> {
    pub agent_id: &'a str,
    pub agent_type: Option<&'a str>,
    pub bucket: &'static str,
    pub cost_usd: Option<f64>,
    pub gate: Option<String>,
    pub has_blocking_findings: Option<bool>,
    pub loop_iters: Option<u32>,
    pub model_pinned: Option<&'a str>,
    pub model_used: Option<&'a str>,
    pub pricing_version: Option<&'a str>,
    pub repo: &'a str,
    pub run_id: &'a str,
    pub schema_valid: bool,
    pub stage: Option<&'a str>,
    pub status: Option<StageStatus>,
    pub task_id: Option<&'a str>,
    pub template: &'a str,
    pub tokens: TokenBreakdown,
    pub tokens_source: &'static str,
    pub v: u32,
}

#[cfg(test)]
#[path = "../../tests/unit/ledger_row_tests.rs"]
mod tests;
