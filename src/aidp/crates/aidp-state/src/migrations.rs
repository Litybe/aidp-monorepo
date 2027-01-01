//! Versioned migrations driven by `PRAGMA user_version`.

use crate::migration_error::MigrationError;
use crate::models::constants::schema::{MIGRATIONS, PRAGMA_USER_VERSION};
use rusqlite::{Connection, TransactionBehavior};

/// Applies every migration of the state database it has not seen.
pub fn migrate(connection: &mut Connection) -> anyhow::Result<()> {
    Ok(run_migrations(connection, MIGRATIONS)?)
}

/// Applies every script the database has not seen, one transaction each.
/// Refuses a database written by a newer binary.
pub fn run_migrations(connection: &mut Connection, scripts: &[&str]) -> Result<(), MigrationError> {
    let current: usize =
        connection.pragma_query_value(None, PRAGMA_USER_VERSION, |row| row.get(0))?;
    if current > scripts.len() {
        return Err(MigrationError::Newer {
            current,
            known: scripts.len(),
        });
    }
    for (index, script) in scripts.iter().enumerate().skip(current) {
        let version = index + 1;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let applied: usize =
            transaction.pragma_query_value(None, PRAGMA_USER_VERSION, |row| row.get(0))?;
        if applied >= version {
            continue;
        }
        transaction
            .execute_batch(script)
            .map_err(|source| MigrationError::Script { version, source })?;
        transaction.pragma_update(None, PRAGMA_USER_VERSION, version)?;
        transaction.commit()?;
    }
    Ok(())
}

/// Schema version stored in the database.
pub fn schema_version(connection: &Connection) -> anyhow::Result<usize> {
    Ok(connection.pragma_query_value(None, PRAGMA_USER_VERSION, |row| row.get(0))?)
}
