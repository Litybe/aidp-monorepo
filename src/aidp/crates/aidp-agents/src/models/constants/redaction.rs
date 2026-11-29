//! What replaces a secret value, and which values count as secrets.

pub const REDACTED_VALUE: &str = "<redacted>";
/// Shortest value masked: shorter ones are flags (`true`, `1`), not credentials.
pub const MIN_SECRET_CHARS: usize = 8;
