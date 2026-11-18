//! The one place that resolves where the state database lives.

use crate::models::constants::paths::{
    ALLOW_DEFAULT_STATE_ENV, CARGO_MANIFEST_DIR_ENV, DB_FILE, DEFAULT_STATE_FORBIDDEN,
    FORBID_DEFAULT_STATE_ENV, GATEWAY_DIR_ACK_ENV, GATEWAY_DIR_ENV, GATEWAY_DIR_NAME,
    HOME_AIDP_DIR, INHERITED_GATEWAY_DIR_FORBIDDEN, TEST_BINARY_DIR, UNRESOLVED_STATE_DIR,
};
use anyhow::anyhow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static FORBID_DEFAULT: AtomicBool = AtomicBool::new(false);

/// The user home directory: `USERPROFILE`, else `HOME`.
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

/// Makes every later fallback to the default state directory an error in this process.
pub fn forbid_default_state() {
    FORBID_DEFAULT.store(true, Ordering::SeqCst);
}

/// Whether the default state directory may not be used: the process flag, `AIDP_FORBID_DEFAULT_STATE`,
/// or a cargo test binary (`target/<profile>/deps` and `CARGO_MANIFEST_DIR` set), unless `AIDP_ALLOW_DEFAULT_STATE` is set.
pub fn default_state_forbidden() -> bool {
    if std::env::var_os(ALLOW_DEFAULT_STATE_ENV).is_some() {
        return false;
    }
    FORBID_DEFAULT.load(Ordering::SeqCst)
        || std::env::var_os(FORBID_DEFAULT_STATE_ENV).is_some()
        || std::env::current_exe().is_ok_and(|exe| {
            is_cargo_test_binary(&exe, std::env::var_os(CARGO_MANIFEST_DIR_ENV).is_some())
        })
}

/// A cargo test binary: `target/<profile>/deps/<exe>` run by cargo (its manifest variable is set).
pub fn is_cargo_test_binary(exe: &Path, run_by_cargo: bool) -> bool {
    let mut ancestors = exe.ancestors().skip(1);
    let in_deps = ancestors
        .next()
        .and_then(Path::file_name)
        .is_some_and(|name| name == TEST_BINARY_DIR);
    run_by_cargo
        && in_deps
        && ancestors
            .nth(1)
            .is_some_and(|dir| dir.file_name().is_some())
}

/// The state directory for the shared default database; an error while the default is forbidden.
pub fn default_state_dir() -> anyhow::Result<PathBuf> {
    if default_state_forbidden() {
        anyhow::bail!(DEFAULT_STATE_FORBIDDEN);
    }
    state_dir()
}

/// Whether `AIDP_GATEWAY_DIR` holding `dir` may be used: always outside a guarded process; inside
/// one only when `AIDP_GATEWAY_DIR_ACK` holds the same value, which the test that chose the
/// directory sets (an inherited variable never has it).
pub fn gateway_dir_allowed(dir: &str, acknowledged: Option<&str>) -> bool {
    !default_state_forbidden() || acknowledged == Some(dir)
}

/// Where the daemon persists everything: `$AIDP_GATEWAY_DIR` or `~/.aidp/gateway`.
/// Fails when the variable is unset and no home directory resolves, and when a guarded process
/// inherited a variable no test acknowledged.
pub fn state_dir() -> anyhow::Result<PathBuf> {
    if let Ok(dir) = std::env::var(GATEWAY_DIR_ENV) {
        if !dir.is_empty() {
            let acknowledged = std::env::var(GATEWAY_DIR_ACK_ENV).ok();
            if !gateway_dir_allowed(&dir, acknowledged.as_deref()) {
                anyhow::bail!(INHERITED_GATEWAY_DIR_FORBIDDEN);
            }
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
