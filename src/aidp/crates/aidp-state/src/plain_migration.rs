//! One-time rewrite of the stored paths an earlier build wrote in a verbatim (`\\?\C:\…`) or
//! malformed (`UNC\server\…`) spelling to the plain one, so they compare equal to what the
//! current build computes. Recorded by its own `meta` marker.

use crate::meta::{meta_get, meta_set};
use crate::models::constants::plain_path::{META_PLAIN_PATHS_DONE, META_VAULT_ROOT};
use crate::models::enums::rewrite_mode::RewriteMode;
use crate::path_rewrite::rewrite_stored_paths;
use crate::run_once::run_once;
use aidp_util::paths::repair_stored_path;
use rusqlite::Connection;

/// Rewrites every stored verbatim or malformed path to its plain spelling, once per database.
/// Returns how many stored values changed (0 when the marker was already there).
pub fn migrate_plain_paths(connection: &mut Connection) -> anyhow::Result<usize> {
    run_once(connection, META_PLAIN_PATHS_DONE, |transaction| {
        let vault = rewrite_vault_root(transaction)?;
        let changed = rewrite_stored_paths(transaction, &respelled, RewriteMode::Respell)?;
        Ok(vault + changed.markers + changed.runs + changed.notes)
    })
}

fn respelled(text: &str) -> Option<String> {
    let repaired = repair_stored_path(text);
    (repaired != text).then_some(repaired)
}

fn rewrite_vault_root(connection: &Connection) -> anyhow::Result<usize> {
    let Some(repaired) = meta_get(connection, META_VAULT_ROOT)?
        .as_deref()
        .and_then(respelled)
    else {
        return Ok(0);
    };
    meta_set(connection, META_VAULT_ROOT, &repaired)?;
    Ok(1)
}

#[cfg(test)]
#[path = "../tests/unit/plain_migration_tests.rs"]
mod tests;
