//! Writes of the `ticket_events` rows on an open connection or transaction.

use crate::model::Status;
use crate::models::constants::sql::{INSERT_EVENT, INSERT_EVENT_IF_ABSENT};
use crate::models::event::Event;
use rusqlite::Connection;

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
