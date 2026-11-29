/// Lowercase phrases of the messages Claude Code ends a turn with when a usage window is exhausted.
pub const QUOTA_MARKERS: &[&str] = &[
    "hour limit reached",
    "weekly limit reached",
    "session limit reached",
    "opus limit reached",
];
