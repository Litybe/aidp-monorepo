//! Append-only transition journal: the `ticket_events` table of the state database
//! (vision §6: "every transition is journalled").
//!
//! **The actor rule (fixed once, here, instead of at every call site):** in
//! this lot only two of the four [`crate::model::Actor`] variants are ever
//! produced. `Actor::Human` is used for exactly the two verbs a person
//! invokes to force a transition — `aidp ticket status` and
//! `aidp ticket cancel` — because those are the only verbs where a human is
//! the one asking for the transition. Every other verb that moves a ticket
//! (`new`, `route`, `edit`, `reindex`'s archive sweep, …) journals
//! `Actor::Cli`. A ticket created over HTTP journals `Actor::Human`. `Actor::Dispatcher` and `Actor::Sync` are reserved for the
//! dispatcher (lot 9a) and the Jira sync (lot 8a); nothing in this lot ever
//! constructs them.

use crate::model::{Actor, Status};
use crate::models::constants::sql::{
    INSERT_EVENT, INSERT_EVENT_IF_ABSENT, SELECT_EVENTS, SELECT_EVENTS_OF,
};
use crate::state_access;
use chrono::{DateTime, Utc};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::Path;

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

/// Writes one event on an open connection or transaction.
pub(crate) fn insert(connection: &Connection, event: &Event) -> anyhow::Result<()> {
    execute(connection, INSERT_EVENT, event).map(|_| ())
}

/// Writes one event unless an identical one exists; whether it was written.
pub(crate) fn insert_if_absent(connection: &Connection, event: &Event) -> anyhow::Result<bool> {
    execute(connection, INSERT_EVENT_IF_ABSENT, event).map(|changed| changed > 0)
}

fn execute(connection: &Connection, sql: &str, event: &Event) -> anyhow::Result<usize> {
    Ok(connection.execute(
        sql,
        rusqlite::params![
            event.ts.timestamp_millis(),
            event.key,
            event.from.map(Status::as_str),
            event.to.as_str(),
            event.actor.as_str(),
            event.reason,
            event.session_id,
        ],
    )?)
}

/// Append `event` to the journal. Best effort: a failure is reported with `tracing` and
/// swallowed, since a journalling problem must never fail the caller's own write.
pub fn append(vault_root: &Path, event: &Event) {
    let written = state_access::ready(vault_root).and_then(|state| {
        state
            .database
            .write(|transaction| insert(transaction, event))
    });
    if let Err(error) = written {
        tracing::warn!(
            "failed to journal the transition of {}: {error:#}",
            event.key
        );
    }
}

/// Read back the journal, most recent last, optionally filtered to one `key`, capped to the
/// last `limit` matching events. A missing database or `limit == 0` yields an empty vec.
pub fn read(vault_root: &Path, key: Option<&str>, limit: usize) -> Vec<Event> {
    if limit == 0 {
        return Vec::new();
    }
    let fetched = state_access::ready(vault_root).and_then(|state| {
        state.database.read(|connection| {
            let (sql, bound): (&str, Vec<rusqlite::types::Value>) = match key {
                Some(key) => (
                    SELECT_EVENTS_OF,
                    vec![key.to_string().into(), (limit as i64).into()],
                ),
                None => (SELECT_EVENTS, vec![(limit as i64).into()]),
            };
            let mut statement = connection.prepare_cached(sql)?;
            let rows = statement.query_map(rusqlite::params_from_iter(bound), |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                ))
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    });
    let rows = match fetched {
        Ok(rows) => rows,
        Err(error) => {
            tracing::warn!("failed to read the ticket journal: {error:#}");
            return Vec::new();
        }
    };
    let stored = rows.len();
    let mut events: Vec<Event> = rows
        .into_iter()
        .filter_map(|(at_ms, key, from, to, actor, reason, session_id)| {
            Some(Event {
                ts: DateTime::from_timestamp_millis(at_ms)?,
                key,
                from: from.and_then(|text| text.parse().ok()),
                to: to.parse().ok()?,
                actor: serde_json::from_value(serde_json::Value::String(actor)).ok()?,
                reason,
                session_id,
            })
        })
        .collect();
    if events.len() < stored {
        let rejected = stored - events.len();
        tracing::warn!("{rejected} unreadable ticket journal rows were left out");
    }
    events.reverse();
    events
}

#[cfg(test)]
#[path = "../tests/unit/ledger_tests.rs"]
mod tests;
