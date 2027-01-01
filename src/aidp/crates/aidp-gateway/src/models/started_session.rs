use crate::models::enums::QueueReason;

/// A session launch: its id and, when it waits in the queue instead of running, why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartedSession {
    pub id: String,
    pub queued: Option<QueueReason>,
}
