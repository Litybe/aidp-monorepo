//! Keys of the context a human gate carries from the step that fed it.

/// Step outputs copied into an inbox item's context.
pub const CONTEXT_OUTPUT_KEYS: [&str; 7] = [
    "verdict",
    "spec_issues",
    "blocked_reason",
    "escalations",
    "findings",
    "summary",
    "follow_ups",
];
/// Context key naming the step the outputs come from.
pub const CONTEXT_FROM_STEP: &str = "from_step";
