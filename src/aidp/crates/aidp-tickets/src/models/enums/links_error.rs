use thiserror::Error;

/// Why a set of ticket links is refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LinksError {
    #[error("a ticket cannot be linked to itself")]
    SelfLink,
    #[error("unknown ticket: {0}")]
    UnknownTicket(String),
    #[error("these links make a cycle")]
    Cycle,
}
