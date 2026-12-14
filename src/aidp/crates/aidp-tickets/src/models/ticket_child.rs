use crate::model::Status;
use serde::Serialize;

/// A sub-task as the ticket view lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TicketChild {
    pub key: String,
    pub summary: String,
    pub status: Status,
}
