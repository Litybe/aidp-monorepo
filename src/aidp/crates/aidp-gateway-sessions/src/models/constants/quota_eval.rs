//! Window matchers and defaults used to normalize provider quota reports.

/// Lowercase substrings identifying a five-hour rolling quota window.
pub const FIVE_HOUR_NEEDLES: [&str; 2] = ["5h", "5 h"];
/// Lowercase substrings identifying a weekly rolling quota window.
pub const WEEKLY_NEEDLES: [&str; 3] = ["weekly", "7d", "7 d"];
/// Signal window name used for monthly request or token caps.
pub const WINDOW_MONTHLY: &str = "monthly";
/// Status label assigned to normalized subscription rate-limit snapshots.
pub const SUBSCRIPTION_STATUS_ALLOWED: &str = "allowed";
/// Fallback duration in seconds for a monthly cap that carries no reset timestamp.
pub const DEFAULT_MONTHLY_SECS: i64 = 30 * 86_400;
/// Model family tokens matched between configured models and multi-family quota windows.
pub const MODEL_FAMILY_TOKENS: [&str; 3] = ["gemini", "claude", "gpt"];
