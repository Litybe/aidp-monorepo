use crate::models::budget_reserves::BudgetReserves;
use crate::models::live_rate_limit::LiveRateLimit;
use aidp_tickets::budget::BudgetStats;
use aidp_tickets::dispatcher_state::BudgetState;
use serde::Serialize;

/// Reply of `GET /api/dispatcher/budget`.
#[derive(Serialize)]
pub struct BudgetExplainer<'a> {
    pub verdict: &'a BudgetState,
    pub live: Option<LiveRateLimit<'a>>,
    pub reserves: BudgetReserves,
    pub unreflected: usize,
    pub stats: &'a BudgetStats,
}
