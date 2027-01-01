use crate::budget::{BudgetStats, RateSnapshot};
use crate::config::BudgetConfig;

/// What [`crate::budget::verdict`] decides from.
#[derive(Debug, Clone, Copy)]
pub struct BudgetInputs<'a> {
    pub snap: Option<&'a RateSnapshot>,
    pub running_dispatcher: usize,
    pub unreflected: usize,
    pub mix: &'a [String],
    pub stats: &'a BudgetStats,
    pub cfg: &'a BudgetConfig,
    pub now_ms: i64,
}
