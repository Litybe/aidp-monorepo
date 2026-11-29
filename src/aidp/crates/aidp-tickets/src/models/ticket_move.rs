use crate::model::{Actor, Status};
use crate::models::enums::adoption_reason::AdoptionReason;

/// A requested status move: where to, who asks, whether a human forces it, and the adoption reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TicketMove {
    pub to: Status,
    pub actor: Actor,
    pub force: bool,
    pub reason: Option<AdoptionReason>,
}
