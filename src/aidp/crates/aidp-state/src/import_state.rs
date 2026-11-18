//! Bookkeeping of the one-time importers: how many times in a row one failed the same way, and
//! the failed state it is given once it keeps failing. A given-up import is not attempted again
//! until [`clear_failures`] (the explicit retry command) runs.

use crate::db::StateDb;
use crate::models::constants::import_state::{
    ATTEMPTS_PREFIX, FAILED_PREFIX, FAILURE_LIMIT, SAVEPOINT,
};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// An importer that failed [`FAILURE_LIMIT`] times in a row with the same error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportFailed {
    pub kind: String,
    pub error: String,
    pub paths: Vec<String>,
    pub attempts: u32,
}

#[derive(Serialize, Deserialize)]
struct Attempts {
    error: String,
    count: u32,
}

fn get(connection: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    connection
        .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()
}

fn put(connection: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;
    Ok(())
}

/// Runs `write` inside a savepoint of `connection`. A failure rolls only that unit back and comes
/// back as `Ok(Err(text))`, so one bad row never fails the batch around it.
pub fn guarded<T>(
    connection: &Connection,
    write: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<Result<T, String>> {
    connection.execute_batch(&format!("SAVEPOINT {SAVEPOINT}"))?;
    match write() {
        Ok(value) => {
            connection.execute_batch(&format!("RELEASE {SAVEPOINT}"))?;
            Ok(Ok(value))
        }
        Err(error) => {
            connection.execute_batch(&format!("ROLLBACK TO {SAVEPOINT}; RELEASE {SAVEPOINT}"))?;
            Ok(Err(format!("{error:#}")))
        }
    }
}

/// Records one failed pass of the importer `kind`; true when it now reached the limit and was
/// given up (its failed state is stored with the failing `paths`).
pub fn note_failure(
    database: &StateDb,
    kind: &str,
    error: &str,
    paths: &[String],
) -> anyhow::Result<bool> {
    database.write(|transaction| {
        let key = format!("{ATTEMPTS_PREFIX}{kind}");
        let previous: Option<Attempts> =
            get(transaction, &key)?.and_then(|text| serde_json::from_str(&text).ok());
        let count = match previous {
            Some(previous) if previous.error == error => previous.count + 1,
            _ => 1,
        };
        let attempts = Attempts {
            error: error.to_string(),
            count,
        };
        put(transaction, &key, &serde_json::to_string(&attempts)?)?;
        if count < FAILURE_LIMIT {
            return Ok(false);
        }
        let failed = ImportFailed {
            kind: kind.to_string(),
            error: error.to_string(),
            paths: paths.to_vec(),
            attempts: count,
        };
        put(
            transaction,
            &format!("{FAILED_PREFIX}{kind}"),
            &serde_json::to_string(&failed)?,
        )?;
        Ok(true)
    })
}

/// Forgets the failed passes of `kind` after a pass that worked.
pub fn note_success(database: &StateDb, kind: &str) -> anyhow::Result<()> {
    database.write(|transaction| {
        transaction.execute(
            "DELETE FROM meta WHERE key = ?1",
            [format!("{ATTEMPTS_PREFIX}{kind}")],
        )?;
        Ok(())
    })
}

/// The given-up state of `kind`, if it was given up.
pub fn failure(database: &StateDb, kind: &str) -> anyhow::Result<Option<ImportFailed>> {
    database.read(|connection| {
        Ok(get(connection, &format!("{FAILED_PREFIX}{kind}"))?
            .and_then(|text| serde_json::from_str(&text).ok()))
    })
}

fn like_prefix(prefix: &str) -> String {
    format!("{prefix}%")
}

/// Every given-up importer, for diagnostics.
pub fn failures(database: &StateDb) -> anyhow::Result<Vec<ImportFailed>> {
    database.read(|connection| {
        let mut statement =
            connection.prepare("SELECT value FROM meta WHERE key LIKE ?1 ORDER BY key")?;
        let rows = statement
            .query_map([like_prefix(FAILED_PREFIX)], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .iter()
            .filter_map(|text| serde_json::from_str(text).ok())
            .collect())
    })
}

/// Explicit retry: forgets every given-up state and attempt count, returns how many importers
/// were given up. The next import pass tries them again.
pub fn clear_failures(database: &StateDb) -> anyhow::Result<usize> {
    let given_up = failures(database)?.len();
    database.write(|transaction| {
        for prefix in [FAILED_PREFIX, ATTEMPTS_PREFIX] {
            transaction.execute("DELETE FROM meta WHERE key LIKE ?1", [like_prefix(prefix)])?;
        }
        Ok(())
    })?;
    Ok(given_up)
}

#[cfg(test)]
#[path = "../tests/unit/import_state_tests.rs"]
mod tests;
