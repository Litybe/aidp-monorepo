use crate::models::ceiling_hit::CeilingHit;

/// Decides whether a new pipeline session may start now.
pub trait BudgetGuard: Send + Sync {
    fn allows(&self, template: &str) -> bool;
    /// The per-ticket ceiling `ticket` reached, `None` while it is within its ceilings.
    fn ticket_ceiling(&self, _ticket: &str) -> Option<CeilingHit> {
        None
    }
    /// Lifts the ceilings of `ticket` after a human approved to continue.
    fn raise_ticket_ceiling(&self, _ticket: &str) -> anyhow::Result<()> {
        Ok(())
    }
}

/// A guard that never refuses.
pub struct AlwaysAllow;

impl BudgetGuard for AlwaysAllow {
    fn allows(&self, _template: &str) -> bool {
        true
    }
}
