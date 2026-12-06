//! The registry of interactive sessions: which provider owns which session it opened.

use crate::db::StateDb;
use rusqlite::params;

/// One registry row: a session `provider` opened and owns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedSessionRow {
    pub provider: String,
    pub session_id: String,
    pub cwd: String,
    pub title: String,
    pub started_at_ms: i64,
}

/// Records `row`; a second record of the same provider and session id keeps the first.
pub fn record(database: &StateDb, row: &OwnedSessionRow) -> anyhow::Result<()> {
    database.write(|transaction| {
        transaction.execute(
            "INSERT OR IGNORE INTO owned_sessions (provider, session_id, cwd, title, started_at_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![row.provider, row.session_id, row.cwd, row.title, row.started_at_ms],
        )?;
        Ok(())
    })
}

/// The rows `provider` owns, newest first; never a row of another provider.
pub fn list(database: &StateDb, provider: &str) -> anyhow::Result<Vec<OwnedSessionRow>> {
    database.read(|connection| {
        let mut statement = connection.prepare(
            "SELECT provider, session_id, cwd, title, started_at_ms FROM owned_sessions WHERE provider = ?1 ORDER BY started_at_ms DESC, session_id",
        )?;
        let rows = statement
            .query_map([provider], |row| {
                Ok(OwnedSessionRow {
                    provider: row.get(0)?,
                    session_id: row.get(1)?,
                    cwd: row.get(2)?,
                    title: row.get(3)?,
                    started_at_ms: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
}

#[cfg(test)]
#[path = "../tests/unit/owned_sessions_tests.rs"]
mod tests;
