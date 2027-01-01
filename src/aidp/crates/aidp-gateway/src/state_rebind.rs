//! `aidp state rebind`: points a state database at a vault that moved or was renamed. Rewrites the
//! recorded vault root, the import markers keyed by vault path and the absolute paths stored in
//! the run rows and the recorded legacy note paths. A stored value is rewritten once, and only when it
//! is the old root or lies under it at a path-component boundary; JSON documents are parsed and their
//! string values rewritten. Everything runs in one transaction.

use crate::models::state_rebind_report::StateRebindReport;
use aidp_state::db::StateDb;
use aidp_state::meta::{meta_get, meta_set};
use aidp_state::models::constants::plain_path::META_VAULT_ROOT;
use aidp_state::models::enums::rewrite_mode::RewriteMode;
use aidp_state::path_rewrite::rewrite_stored_paths;
use aidp_util::paths::{path_under, plain_path_str, repair_stored_path, trim_separators};
use anyhow::bail;
use rusqlite::Connection;
use std::path::Path;

/// Re-points the database at `new_vault`, which must be an existing directory. The caller holds the
/// daemon lock; everything is rewritten in one transaction.
pub fn rebind(database: &StateDb, new_vault: &Path) -> anyhow::Result<StateRebindReport> {
    if !new_vault.is_dir() {
        bail!("{} is not an existing directory", new_vault.display());
    }
    let new_root = plain_path_str(
        &aidp_state::vault_binding::normalize(new_vault)
            .display()
            .to_string(),
    );
    database.write(|transaction| rebind_to(transaction, &new_root))
}

/// The rewrite itself, inside the caller's transaction.
pub(crate) fn rebind_to(
    transaction: &Connection,
    new_root: &str,
) -> anyhow::Result<StateRebindReport> {
    let new_root = trim_separators(&repair_stored_path(new_root));
    let old_root = meta_get(transaction, META_VAULT_ROOT)?;
    let mut report = StateRebindReport {
        old_root: old_root.clone(),
        new_root: new_root.clone(),
        ..StateRebindReport::default()
    };
    meta_set(transaction, META_VAULT_ROOT, &new_root)?;
    let Some(old) = old_root
        .map(|old| trim_separators(&repair_stored_path(&old)))
        .filter(|old| *old != new_root && !old.is_empty())
    else {
        return Ok(report);
    };
    let mapping = Mapping::new(&old, &new_root);
    let changed =
        rewrite_stored_paths(transaction, &|text| mapping.value(text), RewriteMode::Move)?;
    report.markers_renamed = changed.markers;
    report.runs_rewritten = changed.runs;
    report.notes_rewritten = changed.notes;
    Ok(report)
}

/// The old root and its new location, both in the plain spelling.
struct Mapping {
    from: String,
    to: String,
}

impl Mapping {
    fn new(old: &str, new: &str) -> Self {
        Self {
            from: repair_stored_path(old),
            to: repair_stored_path(new),
        }
    }

    /// The value moved to the new root, computed once; `None` when it is not under the old one.
    fn value(&self, text: &str) -> Option<String> {
        let plain = repair_stored_path(text);
        path_under(&plain, &self.from).map(|rest| format!("{}{rest}", self.to))
    }
}

#[cfg(test)]
#[path = "../tests/unit/state_rebind_tests.rs"]
mod tests;
