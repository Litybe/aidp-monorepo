use std::time::Duration;

pub const USAGE_SUBCOMMAND: &str = "usage";
pub const JSON_FLAG: &str = "--json";
pub const PROVIDER_FLAG: &str = "--provider";
pub const PROVIDER_FLAG_PREFIX: &str = "--provider=";
pub const USAGE_TIMEOUT: Duration = Duration::from_secs(20);
pub const MAX_ERROR_CHARS: usize = 200;
pub const ANTHROPIC_PROVIDER: &str = "anthropic";
/// Hermes `--provider` values backed by a rate-limited subscription plan.
pub const SUBSCRIPTION_PROVIDERS: [&str; 4] =
    [ANTHROPIC_PROVIDER, "antigravity", "openai-codex", "copilot"];
pub const SESSION_WINDOW_LABEL: &str = "Current session";
pub const WEEK_WINDOW_LABEL: &str = "Current week";
/// Length in seconds of the session window, for one that reports no reset time.
pub const SESSION_WINDOW_SECS: i64 = 5 * 3600;
/// Length in seconds of the weekly window, for one that reports no reset time.
pub const WEEK_WINDOW_SECS: i64 = 7 * 86_400;
pub const DEFAULT_GROUP_NAME: &str = "Account limits";
pub const PERCENT_SCALE: f64 = 100.0;
/// Smallest known utilization that proves a window is past 1 %.
pub const PAST_ONE_PERCENT: f64 = 0.02;
/// Gap in seconds under which two reset times name the same window.
pub const SAME_WINDOW_TOLERANCE_SECS: u64 = 60;
pub const EMPTY_MESSAGE: &str = "hermes usage returned nothing";
pub const TIMEOUT_MESSAGE: &str = "hermes usage timed out";
