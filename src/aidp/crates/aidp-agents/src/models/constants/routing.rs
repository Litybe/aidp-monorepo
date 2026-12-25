/// Reserved provider id that lets the routing matrix choose the provider.
pub const AUTO_PROVIDER: &str = "auto";
/// Top-level key of config.json holding the routing matrix.
pub const ROUTING_KEY: &str = "routing";
/// Name reported when no rule matched and the default chain applied.
pub const DEFAULT_RULE_NAME: &str = "default";
/// Utilization of a subscription window at which its provider counts as exhausted.
pub const DEFAULT_MAX_UTILIZATION: f64 = 0.95;
/// Minutes a provider stays out of the chain after a session ended on a quota error.
pub const DEFAULT_COOLDOWN_MINUTES: u64 = 30;
pub const MILLIS_PER_MINUTE: i64 = 60_000;
pub const MILLIS_PER_SECOND: i64 = 1_000;
/// Lowercase phrases any provider's quota or rate-limit error carries; a bare `quota` or `rate limit` is not one.
pub const GENERIC_QUOTA_MARKERS: [&str; 10] = [
    "rate_limit_error",
    "rate limit exceeded",
    "too many requests",
    "quota exceeded",
    "exceeded your current quota",
    "usage limit reached",
    "resource_exhausted",
    "status 429",
    "http 429",
    "error 429",
];
pub const REASON_COOLDOWN: &str = "cooldown until";
pub const REASON_WINDOW: &str = "subscription window";
pub const REASON_BUDGET: &str = "budget ceiling reached";
