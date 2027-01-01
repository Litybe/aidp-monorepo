//! The ticket texts waiting in the state database to be indexed: read, cleared, queued once.

use crate::models::constants::ticket_text::{
    CLEAR_PENDING, META_TICKET_TEXT_SEEDED, PENDING_BATCH, PENDING_EXISTS, SEED_PENDING,
    SELECT_META, UPSERT_META,
};
use crate::models::pending_ticket_text::{PendingText, PendingTicketText};
use aidp_state::StateDb;
use rusqlite::OptionalExtension;

/// Whether any ticket text waits to be indexed; one indexed read.
pub fn has_pending(database: &StateDb) -> bool {
    database
        .read(|connection| {
            Ok(connection
                .query_row(PENDING_EXISTS, [], |_| Ok(()))
                .optional()?
                .is_some())
        })
        .unwrap_or(false)
}

/// The `limit` oldest pending ticket texts.
pub fn read_batch(database: &StateDb, limit: usize) -> anyhow::Result<Vec<PendingTicketText>> {
    database.read(|connection| {
        let mut statement = connection.prepare_cached(PENDING_BATCH)?;
        let rows = statement.query_map([limit as i64], |row| {
            let service: Option<String> = row.get(2)?;
            let summary: Option<String> = row.get(3)?;
            let body: Option<String> = row.get(4)?;
            Ok(PendingTicketText {
                key: row.get(0)?,
                queued_at_ms: row.get(1)?,
                text: match (service, summary, body) {
                    (Some(service), Some(summary), Some(body)) => Some(PendingText {
                        service,
                        summary,
                        body,
                    }),
                    _ => None,
                },
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}

/// Removes the entries of `batch`, except those whose ticket text changed again since they were read.
pub fn clear(database: &StateDb, batch: &[PendingTicketText]) -> anyhow::Result<()> {
    database.write(|transaction| {
        for pending in batch {
            transaction.execute(
                CLEAR_PENDING,
                rusqlite::params![pending.key, pending.queued_at_ms],
            )?;
        }
        Ok(())
    })
}

/// Queues the text of every existing ticket, once per database.
pub fn seed_once(database: &StateDb) -> anyhow::Result<bool> {
    let seeded = database.read(|connection| {
        Ok(connection
            .query_row(SELECT_META, [META_TICKET_TEXT_SEEDED], |row| {
                row.get::<_, String>(0)
            })
            .optional()?
            .is_some())
    })?;
    if seeded {
        return Ok(false);
    }
    database.write(|transaction| {
        let queued = transaction.execute(SEED_PENDING, [])?;
        transaction.execute(
            UPSERT_META,
            [
                META_TICKET_TEXT_SEEDED,
                &aidp_util::time::iso_millis(chrono::Utc::now()),
            ],
        )?;
        tracing::info!(tickets = queued, "ticket texts queued for the memory index");
        Ok(true)
    })
}

#[cfg(test)]
#[path = "../tests/unit/ticket_text_feed_tests.rs"]
mod tests;
