//! Drops the body, extra keys and journal of tickets archived for longer than the retention period.

use crate::models::constants::sql::{
    DELETE_TICKET_COLD, DELETE_TICKET_EVENTS, MARK_TICKET_PURGED, SELECT_PURGEABLE_TICKETS,
};
use aidp_state::db::StateDb;
use rusqlite::params;

/// Purges up to `limit` archived done or cancelled tickets archived before `cutoff_ms`, oldest first; the row stays.
pub fn purge_details(database: &StateDb, cutoff_ms: i64, limit: usize) -> anyhow::Result<usize> {
    database.write(|transaction| {
        let rows: Vec<(i64, String)> = {
            let mut select = transaction.prepare_cached(SELECT_PURGEABLE_TICKETS)?;
            let rows = select
                .query_map(params![cutoff_ms, limit as i64], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };
        for (num, key) in &rows {
            transaction.execute(MARK_TICKET_PURGED, [num])?;
            transaction.execute(DELETE_TICKET_COLD, [num])?;
            transaction.execute(DELETE_TICKET_EVENTS, [key])?;
        }
        Ok(rows.len())
    })
}
