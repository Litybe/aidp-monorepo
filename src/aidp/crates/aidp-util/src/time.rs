//! RFC 3339 instants as the daemon writes and reads them.

use chrono::{DateTime, SecondsFormat, TimeZone, Utc};

pub const SECONDS_PER_MINUTE: u64 = 60;
pub const MILLIS_PER_SECOND: i64 = 1_000;
pub const MILLIS_PER_MINUTE: i64 = 60 * MILLIS_PER_SECOND;
pub const MILLIS_PER_HOUR: i64 = 60 * MILLIS_PER_MINUTE;

/// `2026-12-22T10:00:00.000Z`: the format to store and to compare as text.
#[expect(
    clippy::disallowed_methods,
    reason = "the one place that writes an instant"
)]
pub fn iso_millis(instant: DateTime<Utc>) -> String {
    instant.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Epoch milliseconds of an RFC 3339 text; `None` when it does not parse.
pub fn millis_of(rfc3339: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(rfc3339)
        .ok()
        .map(|instant| instant.timestamp_millis())
}

/// The inverse of [`millis_of`]; `None` outside the range chrono represents.
pub fn iso_of_millis(millis: i64) -> Option<String> {
    Utc.timestamp_millis_opt(millis).single().map(iso_millis)
}

#[cfg(test)]
#[path = "../tests/unit/time_tests.rs"]
mod tests;
