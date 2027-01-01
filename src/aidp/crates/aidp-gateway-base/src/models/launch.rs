use crate::models::queued_launch::QueuedLaunch;
use crate::models::session_record::SessionRecord;
use serde_json::{json, Value};

/// The outcome of a launch attempt: either it started immediately, or the
/// project was already busy and it was parked in the queue.
pub enum Launch {
    Started(Box<SessionRecord>),
    Queued(Box<QueuedLaunch>),
}

impl Launch {
    pub fn id(&self) -> &str {
        match self {
            Launch::Started(rec) => &rec.id,
            Launch::Queued(q) => &q.id,
        }
    }

    pub fn status(&self) -> &str {
        match self {
            Launch::Started(rec) => rec.status.as_str(),
            Launch::Queued(q) => &q.status,
        }
    }

    pub fn record(&self) -> Option<&SessionRecord> {
        match self {
            Launch::Started(rec) => Some(rec.as_ref()),
            Launch::Queued(_) => None,
        }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Launch::Started(rec) => json!(rec),
            Launch::Queued(q) => q.public(),
        }
    }
}
