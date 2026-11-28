//! Limits and messages of the provider session ids.

/// Longest session id a provider accepts: it ends up in an argument of the agent's command line.
pub const MAX_SESSION_ID_CHARS: usize = 64;
pub const INVALID_SESSION_ID: &str =
    "cannot resume: the stored session id is not a valid identifier";
