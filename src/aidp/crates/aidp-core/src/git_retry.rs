//! `git` runs that wait out a `*.lock` held by another git process.

use std::time::Duration;

use crate::models::constants::git_lock::{
    LOCK_ATTEMPTS, LOCK_FILE_MARKER, LOCK_HELD_MARKERS, LOCK_RETRY_DELAY,
};
use crate::tool_client::{checked, ToolError};
use crate::{models::process::ProcessSpec, process_runner::ProcessRunner};

/// True when git's error says a `*.lock` file is held by another git process.
pub fn is_lock_contention(stderr: &str) -> bool {
    stderr.contains(LOCK_FILE_MARKER)
        && LOCK_HELD_MARKERS
            .iter()
            .any(|marker| stderr.contains(marker))
}

/// [`checked`], retried a bounded number of times while git reports a held lock.
pub fn checked_retrying(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    spec: &ProcessSpec,
) -> Result<Vec<u8>, ToolError> {
    let mut attempt = 1;
    loop {
        match checked(runner, spec) {
            Err(ToolError::Failed { stderr, .. })
                if attempt < LOCK_ATTEMPTS && is_lock_contention(&stderr) =>
            {
                sleeper(LOCK_RETRY_DELAY * attempt);
                attempt += 1;
            }
            done => return done,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/git_retry_tests.rs"]
mod tests;
