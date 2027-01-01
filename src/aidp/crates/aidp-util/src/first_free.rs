//! The first path of a numbered series that nothing holds.

use std::path::PathBuf;

/// `candidate(1)`, else `candidate(2)` and so on: the first that does not exist.
pub fn first_free(candidate: impl Fn(i64) -> PathBuf) -> PathBuf {
    let mut attempt = 1;
    loop {
        let path = candidate(attempt);
        if !path.exists() {
            return path;
        }
        attempt += 1;
    }
}

#[cfg(test)]
#[path = "../tests/unit/first_free_tests.rs"]
mod tests;
