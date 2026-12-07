//! Thresholds, names and window matchers of the per-subscription quota aggregate.

/// Used fraction from which a subscription window is `warn`.
pub const WARN_USED_FRACTION: f64 = 0.65;
/// Used fraction from which a subscription window is `critical`.
pub const CRITICAL_USED_FRACTION: f64 = 0.85;
/// Subscription id of the Claude plan.
pub const SUBSCRIPTION_CLAUDE: &str = "claude";
/// Subscription id of the Antigravity plan; also the runner and group-name marker that selects it.
pub const SUBSCRIPTION_ANTIGRAVITY: &str = "antigravity";
/// Lowercase substrings of a window name that mark a five-hour window.
pub const FIVE_HOUR_NEEDLES: [&str; 2] = ["5h", "5 h"];
/// Lowercase substrings of a window name that mark a weekly window.
pub const WEEKLY_NEEDLES: [&str; 3] = ["weekly", "7d", "7 d"];
