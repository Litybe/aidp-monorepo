//! The one place that resolves where the state database lives.

use crate::models::constants::paths::{
    DB_FILE, GATEWAY_DIR_ENV, GATEWAY_DIR_NAME, HOME_AIDP_DIR, UNRESOLVED_STATE_DIR,
};
use aidp_core::vault::home_dir;
use anyhow::anyhow;
use std::path::{Path, PathBuf};

/// Where the daemon persists everything: `$AIDP_GATEWAY_DIR` or `~/.aidp/gateway`.
/// Fails when the variable is unset and no home directory resolves.
pub fn state_dir() -> anyhow::Result<PathBuf> {
    if let Ok(dir) = std::env::var(GATEWAY_DIR_ENV) {
        if !dir.is_empty() {
            return Ok(PathBuf::from(dir));
        }
    }
    let home = home_dir().ok_or_else(|| anyhow!(UNRESOLVED_STATE_DIR))?;
    Ok(home.join(HOME_AIDP_DIR).join(GATEWAY_DIR_NAME))
}

/// Path of the state database under a state directory.
pub fn db_path(state_dir: &Path) -> PathBuf {
    state_dir.join(DB_FILE)
}

#[cfg(test)]
#[path = "../tests/unit/paths_tests.rs"]
mod tests;
