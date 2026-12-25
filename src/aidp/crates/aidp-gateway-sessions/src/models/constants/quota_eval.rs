//! Window matchers and defaults used to normalize provider quota reports.

/// Lowercase substrings identifying a five-hour rolling quota window.
pub const FIVE_HOUR_NEEDLES: [&str; 2] = ["5h", "5 h"];
/// Lowercase substrings identifying a weekly rolling quota window.
pub const WEEKLY_NEEDLES: [&str; 3] = ["weekly", "7d", "7 d"];
/// Signal window name used for monthly request or token caps.
pub const WINDOW_MONTHLY: &str = "monthly";
/// Status label assigned to normalized subscription rate-limit snapshots.
pub const SUBSCRIPTION_STATUS_ALLOWED: &str = "allowed";
/// Fallback duration in seconds for a fresh five-hour window that carries no reset timestamp.
pub const DEFAULT_FIVE_HOUR_SECS: i64 = 5 * 3600;
/// Fallback duration in seconds for a fresh weekly window that carries no reset timestamp.
pub const DEFAULT_SEVEN_DAY_SECS: i64 = 7 * 86_400;
/// Fallback duration in seconds for a monthly cap that carries no reset timestamp.
pub const DEFAULT_MONTHLY_SECS: i64 = 30 * 86_400;
/// Milliseconds in one second.
pub const MILLIS_PER_SECOND: i64 = 1000;
/// Model family tokens matched between configured models and multi-family quota windows.
pub const MODEL_FAMILY_TOKENS: [&str; 3] = ["gemini", "claude", "gpt"];
/// Flag naming the backend provider in Hermes entry arguments.
pub const HERMES_PROVIDER_FLAG: &str = "--provider";
/// Inline prefix naming the backend provider in Hermes entry arguments.
pub const HERMES_PROVIDER_FLAG_PREFIX: &str = "--provider=";
