use aidp_tickets::budget::{RateSnapshot, Verdict};
use aidp_tickets::dispatcher_state::ProviderBudgetState;

/// Aggregate result of evaluating every provider in the active routing chain.
#[derive(Debug, Clone)]
pub struct MultiBudgetEvaluation {
    pub verdict: Verdict,
    pub custom_why: Option<String>,
    pub snapshot: Option<RateSnapshot>,
    pub reserve_5h: f64,
    pub reserve_7d: f64,
    pub unreflected: usize,
    pub active_provider: Option<String>,
    pub fallback_from: Option<String>,
    pub providers: Vec<ProviderBudgetState>,
}
