//! The known-failures file: one full test name per line, `#` lines and blanks ignored.

use crate::error::UnityError;
use crate::models::constants::report::KNOWN_FAILURES_COMMENT;
use std::collections::HashSet;
use std::path::Path;

/// The names the text lists.
pub fn parse_known_failures(text: &str) -> HashSet<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(KNOWN_FAILURES_COMMENT))
        .map(str::to_string)
        .collect()
}

/// Reads the file; a missing file lists nothing.
pub fn read_known_failures(path: &Path) -> Result<HashSet<String>, UnityError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(parse_known_failures(&text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(HashSet::new()),
        Err(error) => Err(error.into()),
    }
}

/// Splits `failed` into `(ko, known_failures)`, each in its original order.
pub fn split_known_failures(
    failed: &[String],
    known: &HashSet<String>,
) -> (Vec<String>, Vec<String>) {
    failed
        .iter()
        .cloned()
        .partition(|name| !known.contains(name))
}

#[cfg(test)]
#[path = "../tests/unit/known_failures_tests.rs"]
mod tests;
