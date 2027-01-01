//! Retries and staleness of git commands that meet a `*.lock` file held by another git process.

use std::time::Duration;

/// Age past which a lock still held once the retries are spent is reported as stale.
pub const STALE_LOCK_AGE: Duration = Duration::from_secs(600);
/// Index lock file inside the git directory.
pub const INDEX_LOCK_FILE: &str = "index.lock";
/// Quote around the path git names in its lock error.
pub const LOCK_PATH_QUOTE: char = '\'';
/// `git rev-parse` flag printing the absolute git directory.
pub const ABSOLUTE_GIT_DIR_FLAG: &str = "--absolute-git-dir";
/// Seconds in a minute, for the age of a stale lock.
pub const SECONDS_PER_MINUTE: u64 = aidp_util::time::SECONDS_PER_MINUTE;
