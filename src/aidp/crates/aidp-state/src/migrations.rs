//! Versioned migrations driven by `PRAGMA user_version`.

use crate::models::constants::schema::{MIGRATIONS, PRAGMA_USER_VERSION};
use anyhow::{bail, Context};
use rusqlite::{Connection, TransactionBehavior};

/// Applies every migration the database has not seen, one transaction each.
/// Refuses a database written by a newer binary.
pub fn migrate(connection: &mut Connection) -> anyhow::Result<()> {
    let current = schema_version(connection)?;
    if current > MIGRATIONS.len() {
        bail!(
            "the state database is at schema version {current} but this binary knows {}: upgrade aidp",
            MIGRATIONS.len()
        );
    }
    for (index, script) in MIGRATIONS.iter().enumerate().skip(current) {
        let version = index + 1;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let applied: usize =
            transaction.pragma_query_value(None, PRAGMA_USER_VERSION, |row| row.get(0))?;
        if applied >= version {
            continue;
        }
        transaction
            .execute_batch(script)
            .with_context(|| format!("applying state migration {version}"))?;
        transaction.pragma_update(None, PRAGMA_USER_VERSION, version)?;
        transaction.commit()?;
    }
    Ok(())
}

/// Schema version stored in the database.
pub fn schema_version(connection: &Connection) -> anyhow::Result<usize> {
    Ok(connection.pragma_query_value(None, PRAGMA_USER_VERSION, |row| row.get(0))?)
}
