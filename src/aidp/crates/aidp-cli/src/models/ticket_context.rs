use aidp_tickets::model::Ticket;
use serde_json::Value;

/// What `aidp flow` knows of ticket `key`, read once: its vault note and the flow's snapshot.
pub struct TicketContext {
    pub key: String,
    pub local: Option<Ticket>,
    /// `Value::Null` when no flow has this ticket.
    pub snapshot: Value,
}
