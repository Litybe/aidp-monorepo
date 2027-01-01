use std::collections::HashMap;

use crate::config::DispatcherConfig;
use crate::model::Ticket;
use crate::plan::{BudgetGate, LaneLoad, RunningSlot, TemplateCatalog};

/// What [`crate::plan::plan`] reads. No holders: no project is capped. No lanes: no flow runs.
#[derive(Debug, Clone, Copy)]
pub struct PlanInputs<'a> {
    pub candidates: &'a [Ticket],
    pub running: &'a [RunningSlot],
    pub budget: &'a BudgetGate,
    pub templates: &'a TemplateCatalog,
    pub cfg: &'a DispatcherConfig,
    pub worktree_holders: Option<&'a HashMap<String, Vec<String>>>,
    pub lanes: Option<&'a LaneLoad<'a>>,
}
