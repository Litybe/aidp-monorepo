//! The advisory lock a daemon holds on `<state_dir>/daemon.lock` for as long as it runs. The
//! maintenance commands try to take it: when they cannot, a daemon is running and they refuse.

use crate::models::constants::daemon_lock::DAEMON_LOCK_FILE;
use anyhow::{bail, Context};
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

/// How a lock attempt treats a filesystem that cannot lock files at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LockPolicy {
    /// A daemon starts anyway, with a loud warning that single-instance protection is off.
    Daemon,
    /// A maintenance command refuses unless `force`.
    Maintenance { force: bool },
}

/// An exclusive lock on the daemon lock file of a state directory, released on drop. On a
/// filesystem that cannot lock files it is held without protection ([`Self::is_protected`]).
#[derive(Debug)]
pub struct DaemonLock {
    _file: File,
    protected: bool,
}

impl DaemonLock {
    /// Takes the lock for a daemon starting on `state_dir`; an error when another daemon holds it.
    /// When the filesystem cannot lock files the daemon still starts, with a loud warning that
    /// two daemons on this state directory are not detected.
    pub fn acquire(state_dir: &Path) -> anyhow::Result<DaemonLock> {
        Self::take(state_dir, LockPolicy::Daemon)
    }

    /// Takes the lock for a maintenance command; an error, with the daemon's name in it, when a
    /// daemon holds it and on every other failure (the check fails closed). A lock file with no
    /// holder, left by a stopped daemon, does not block.
    pub fn exclusive(state_dir: &Path) -> anyhow::Result<DaemonLock> {
        Self::exclusive_with(state_dir, false)
    }

    /// [`Self::exclusive`]; on a filesystem that cannot lock files `force` lets the command go on
    /// without knowing whether a daemon runs.
    pub fn exclusive_with(state_dir: &Path, force: bool) -> anyhow::Result<DaemonLock> {
        Self::take(state_dir, LockPolicy::Maintenance { force })
    }

    /// False when the filesystem cannot lock files: nothing stops a second daemon.
    pub fn is_protected(&self) -> bool {
        self.protected
    }

    fn take(state_dir: &Path, policy: LockPolicy) -> anyhow::Result<DaemonLock> {
        let path = state_dir.join(DAEMON_LOCK_FILE);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .with_context(|| format!("opening {} to check for a running daemon", path.display()))?;
        let attempt = file.try_lock();
        Self::settle(file, attempt, state_dir, policy)
    }

    fn settle(
        file: File,
        attempt: Result<(), TryLockError>,
        state_dir: &Path,
        policy: LockPolicy,
    ) -> anyhow::Result<DaemonLock> {
        let path = state_dir.join(DAEMON_LOCK_FILE);
        match attempt {
            Ok(()) => Ok(DaemonLock {
                _file: file,
                protected: true,
            }),
            Err(TryLockError::WouldBlock) => bail!(
                "a daemon is running against this state directory: stop it first: {} is locked by another process (state directory {})",
                path.display(),
                state_dir.display()
            ),
            Err(TryLockError::Error(error)) if lock_unsupported(&error) => match policy {
                LockPolicy::Daemon => {
                    tracing::warn!(
                        "the filesystem of {} cannot lock files ({error}): single-instance protection is UNAVAILABLE, a second daemon on this state directory will not be refused",
                        state_dir.display()
                    );
                    Ok(DaemonLock {
                        _file: file,
                        protected: false,
                    })
                }
                LockPolicy::Maintenance { force: true } => {
                    tracing::warn!(
                        "the filesystem of {} cannot lock files ({error}): --force given, going on without checking for a running daemon",
                        state_dir.display()
                    );
                    Ok(DaemonLock {
                        _file: file,
                        protected: false,
                    })
                }
                LockPolicy::Maintenance { force: false } => bail!(
                    "the filesystem of {} cannot lock files ({error}), so a running daemon cannot be detected: stop every daemon on this state directory yourself, then pass --force",
                    state_dir.display()
                ),
            },
            Err(TryLockError::Error(error)) => Err(error).with_context(|| {
                format!(
                    "locking {} to check for a running daemon: refusing to continue",
                    path.display()
                )
            }),
        }
    }
}

/// Whether `error` says the filesystem has no file locks (as opposed to a lock held or a failure).
fn lock_unsupported(error: &std::io::Error) -> bool {
    if error.kind() == std::io::ErrorKind::Unsupported {
        return true;
    }
    let codes: &[i32] = if cfg!(target_os = "linux") {
        &[37, 38, 95]
    } else if cfg!(target_os = "macos") {
        &[77, 78, 45, 102]
    } else if cfg!(windows) {
        &[1, 50]
    } else {
        &[]
    };
    error
        .raw_os_error()
        .is_some_and(|code| codes.contains(&code))
}

#[cfg(test)]
#[path = "../tests/unit/daemon_lock_tests.rs"]
mod tests;
