//! Studio interface preferences kept by the daemon: one JSON text per key.

use crate::db::StateDb;
use rusqlite::params;
use std::collections::BTreeMap;

/// Every stored preference; a value that is not valid JSON is skipped.
pub fn all(database: &StateDb) -> anyhow::Result<BTreeMap<String, serde_json::Value>> {
    database.read(|connection| {
        let mut statement = connection.prepare("SELECT key, value FROM ui_prefs")?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(key, text)| match serde_json::from_str(&text) {
                Ok(value) => Some((key, value)),
                Err(error) => {
                    tracing::warn!(%error, key, "unreadable preference ignored");
                    None
                }
            })
            .collect())
    })
}

/// Stores each entry of `changes`; a `null` value removes its key.
pub fn patch(
    database: &StateDb,
    changes: &serde_json::Map<String, serde_json::Value>,
) -> anyhow::Result<()> {
    database.write(|transaction| {
        for (key, value) in changes {
            if value.is_null() {
                transaction.execute("DELETE FROM ui_prefs WHERE key = ?1", [key])?;
            } else {
                transaction.execute(
                    "INSERT INTO ui_prefs (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![key, value.to_string()],
                )?;
            }
        }
        Ok(())
    })
}

#[cfg(test)]
#[path = "../tests/unit/ui_prefs_tests.rs"]
mod tests;
