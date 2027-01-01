//! The key/value rows of the `meta` table.

use rusqlite::{Connection, OptionalExtension};

const SELECT_META: &str = "SELECT value FROM meta WHERE key = ?1";
const UPSERT_META: &str = "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value";

/// Reads one `meta` row.
pub fn meta_get(connection: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    connection
        .query_row(SELECT_META, [key], |row| row.get(0))
        .optional()
}

/// Writes one `meta` row.
pub fn meta_set(connection: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    connection.execute(UPSERT_META, [key, value]).map(|_| ())
}

#[cfg(test)]
#[path = "../tests/unit/meta_tests.rs"]
mod tests;
