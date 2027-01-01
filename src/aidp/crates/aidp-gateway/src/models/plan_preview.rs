use aidp_tickets::dispatcher_state::BudgetState;
use aidp_tickets::plan::DispatchPlan;
use serde::Serialize;

/// The dry run of a tick: the plan, the budget verdict, and `mode` when the dispatcher is paused.
#[derive(Serialize)]
pub struct PlanPreview<'a> {
    #[serde(flatten)]
    pub plan: &'a DispatchPlan,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<&'static str>,
    pub budget: &'a BudgetState,
}
