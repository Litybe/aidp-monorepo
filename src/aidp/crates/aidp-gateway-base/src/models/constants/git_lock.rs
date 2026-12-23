//! Retries and staleness of git commands that meet a `*.lock` file held by another git process.

use std::time::Duration;

/// Attempts made on a git command that meets a lock held by another git process.
pub const LOCK_ATTEMPTS: u32 = 6;
/// Pause before the first retry on a held lock; it grows with each attempt.
pub const LOCK_RETRY_DELAY: Duration = Duration::from_millis(500);
/// Suffix of every git lock file, as git names it in its error.
pub const LOCK_FILE_MARKER: &str = ".lock";
/// Phrases of git's error when a lock file is already held.
pub const LOCK_HELD_MARKERS: [&str; 3] = ["File exists", "Unable to create", "another git process"];
/// Age past which a lock still held once the retries are spent is reported as stale.
pub const STALE_LOCK_AGE: Duration = Duration::from_secs(600);
/// Index lock file inside the git directory.
pub const INDEX_LOCK_FILE: &str = "index.lock";
/// Quote around the path git names in its lock error.
pub const LOCK_PATH_QUOTE: char = '\'';
/// `git rev-parse` flag printing the absolute git directory.
pub const ABSOLUTE_GIT_DIR_FLAG: &str = "--absolute-git-dir";
/// Seconds in a minute, for the age of a stale lock.
pub const SECONDS_PER_MINUTE: u64 = 60;
