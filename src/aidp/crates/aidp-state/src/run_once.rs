//! One-time work recorded by a `meta` marker.

use crate::meta::{meta_get, meta_set};
use rusqlite::{Connection, TransactionBehavior};

const DONE: &str = "1";

/// Runs `work` and records `marker` in one IMMEDIATE transaction, unless the marker is there.
/// Returns what `work` changed, 0 when it did not run.
pub fn run_once(
    connection: &mut Connection,
    marker: &str,
    work: impl FnOnce(&Connection) -> anyhow::Result<usize>,
) -> anyhow::Result<usize> {
    if meta_get(connection, marker)?.is_some() {
        return Ok(0);
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if meta_get(&transaction, marker)?.is_some() {
        return Ok(0);
    }
    let changed = work(&transaction)?;
    meta_set(&transaction, marker, DONE)?;
    transaction.commit()?;
    Ok(changed)
}
