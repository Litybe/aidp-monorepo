//! Retries of git commands that meet a `*.lock` file held by another git process.

use std::time::Duration;

/// Attempts made on a git command that meets a lock held by another git process.
pub const LOCK_ATTEMPTS: u32 = 6;
/// Pause before the first retry on a held lock; it grows with each attempt.
pub const LOCK_RETRY_DELAY: Duration = Duration::from_millis(500);
/// Suffix of every git lock file, as git names it in its error.
pub const LOCK_FILE_MARKER: &str = ".lock";
/// Phrases of git's error when a lock file is already held.
pub const LOCK_HELD_MARKERS: [&str; 3] = ["File exists", "Unable to create", "another git process"];
