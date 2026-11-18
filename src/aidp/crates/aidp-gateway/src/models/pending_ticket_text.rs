/// A ticket whose text waits to be indexed; `text` is `None` when the ticket no longer exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTicketText {
    pub key: String,
    pub queued_at_ms: i64,
    pub text: Option<PendingText>,
}

/// Service, summary and body of a pending ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingText {
    pub service: String,
    pub summary: String,
    pub body: String,
}
