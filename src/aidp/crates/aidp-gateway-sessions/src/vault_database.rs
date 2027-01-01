//! The state database serving a vault or a path under it.

use aidp_state::db::StateDb;
use std::path::Path;
use std::sync::Arc;

/// The database serving `anchor`; `None`, with the reason logged, when it cannot be opened.
pub(crate) fn database_of_vault(anchor: &Path) -> Option<Arc<StateDb>> {
    match aidp_state::vault_binding::resolve_for_vault(anchor) {
        Ok((database, _)) => Some(database),
        Err(error) => {
            tracing::warn!(%error, anchor = %anchor.display(), "state database not opened");
            None
        }
    }
}
