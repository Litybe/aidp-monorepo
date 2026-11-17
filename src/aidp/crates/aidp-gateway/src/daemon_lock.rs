//! The advisory lock a daemon holds on `<state_dir>/daemon.lock` for as long as it runs. The
//! maintenance commands try to take it: when they cannot, a daemon is running and they refuse.

use crate::models::constants::daemon_lock::{DAEMON_LOCK_FILE, DAEMON_RUNNING};
use anyhow::{bail, Context};
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

/// An exclusive lock on the daemon lock file of a state directory, released on drop.
#[derive(Debug)]
pub struct DaemonLock {
    _file: File,
}

impl DaemonLock {
    /// Takes the lock for a daemon starting on `state_dir`; an error when another daemon holds it.
    pub fn acquire(state_dir: &Path) -> anyhow::Result<DaemonLock> {
        Self::take(state_dir)
    }

    /// Takes the lock for a maintenance command; an error, with the daemon's name in it, when a
    /// daemon holds it and on every other failure (the check fails closed). A lock file with no
    /// holder, left by a stopped daemon, does not block.
    pub fn exclusive(state_dir: &Path) -> anyhow::Result<DaemonLock> {
        Self::take(state_dir)
    }

    fn take(state_dir: &Path) -> anyhow::Result<DaemonLock> {
        let path = state_dir.join(DAEMON_LOCK_FILE);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .with_context(|| format!("opening {} to check for a running daemon", path.display()))?;
        match file.try_lock() {
            Ok(()) => Ok(DaemonLock { _file: file }),
            Err(TryLockError::WouldBlock) => bail!(
                "{DAEMON_RUNNING}: {} is locked by another process (state directory {})",
                path.display(),
                state_dir.display()
            ),
            Err(TryLockError::Error(error)) => Err(error).with_context(|| {
                format!(
                    "locking {} to check for a running daemon: refusing to continue",
                    path.display()
                )
            }),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/daemon_lock_tests.rs"]
mod tests;
