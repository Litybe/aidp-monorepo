//! The one reader of unified diff hunk headers.

use crate::models::constants::hunk_header::{
    HUNK_END, HUNK_NEW_RANGE_PREFIX, HUNK_PREFIX, HUNK_RANGE_SEPARATOR, HUNK_RIGHT_SEPARATOR,
};
use std::str::FromStr;

/// The old and new ranges (`start[,count]`) of a header; the closing `@@` is not required.
pub fn ranges(line: &str) -> Option<(&str, &str)> {
    let ranges = line.strip_prefix(HUNK_PREFIX)?.split(HUNK_END).next()?;
    ranges.split_once(HUNK_RIGHT_SEPARATOR)
}

/// The start line of a range.
pub fn range_start<T: FromStr>(range: &str) -> Option<T> {
    range.split(HUNK_RANGE_SEPARATOR).next()?.parse().ok()
}

/// The new-file start of any header holding a `+` range, combined diffs included.
pub fn new_start<T: FromStr>(header: &str) -> Option<T> {
    let range = header
        .split_whitespace()
        .find(|token| token.starts_with(HUNK_NEW_RANGE_PREFIX))?;
    range_start(range.trim_start_matches(HUNK_NEW_RANGE_PREFIX))
}

#[cfg(test)]
#[path = "../tests/unit/hunk_header_tests.rs"]
mod tests;
