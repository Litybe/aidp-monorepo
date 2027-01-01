//! Switching a file database to write-ahead logging.

use crate::models::constants::pragmas::{
    JOURNAL_MODE_WAL, PRAGMA_JOURNAL_MODE, WAL_RETRY_SLEEP_MS,
};
use rusqlite::Connection;
use std::time::{Duration, Instant};

/// Switches to WAL; SQLite reports `SQLITE_BUSY` without waiting when two connections convert
/// a brand-new file at once, so the switch is retried for as long as `timeout`.
pub fn enable_wal(connection: &Connection, timeout: Duration) -> rusqlite::Result<()> {
    let deadline = Instant::now() + timeout;
    loop {
        match connection.pragma_update(None, PRAGMA_JOURNAL_MODE, JOURNAL_MODE_WAL) {
            Err(rusqlite::Error::SqliteFailure(error, _))
                if error.code == rusqlite::ErrorCode::DatabaseBusy && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(WAL_RETRY_SLEEP_MS));
            }
            other => return other,
        }
    }
}
