use crate::model::{Actor, Status};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// One journalled transition. `from` is `None` for a ticket's very first
/// event (creation has no prior status); every other field is required.
/// `reason` and `session_id` use `skip_serializing_if` (alongside `from`) so
/// the common case — a `Cli`-actor transition with no reason and no session —
/// stays a short line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub ts: DateTime<Utc>,
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Status>,
    pub to: Status,
    pub actor: Actor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

impl Event {
    /// An event stamped now, without reason or session.
    pub fn new(key: impl Into<String>, from: Option<Status>, to: Status, actor: Actor) -> Self {
        Self {
            ts: Utc::now(),
            key: key.into(),
            from,
            to,
            actor,
            reason: None,
            session_id: None,
        }
    }

    /// The same event carrying `reason`.
    pub fn with_reason(mut self, reason: impl Into<Option<String>>) -> Self {
        self.reason = reason.into();
        self
    }

    /// The same event carrying `session_id`.
    pub fn with_session(mut self, session_id: impl Into<Option<String>>) -> Self {
        self.session_id = session_id.into();
        self
    }
}
