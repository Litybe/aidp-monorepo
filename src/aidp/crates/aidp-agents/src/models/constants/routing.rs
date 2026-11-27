/// Reserved provider id that lets the routing matrix choose the provider.
pub const AUTO_PROVIDER: &str = "auto";
/// Top-level key of config.json holding the routing matrix.
pub const ROUTING_KEY: &str = "routing";
/// Name reported when no rule matched and the default chain applied.
pub const DEFAULT_RULE_NAME: &str = "default";
/// Utilization of a subscription window at which its provider counts as exhausted.
pub const DEFAULT_CLAUDE_MAX_UTILIZATION: f64 = 0.95;
/// Minutes a provider stays out of the chain after a session ended on a quota error.
pub const DEFAULT_COOLDOWN_MINUTES: u64 = 30;
pub const MILLIS_PER_MINUTE: i64 = 60_000;
pub const MILLIS_PER_SECOND: i64 = 1_000;
/// Environment keys that give a Claude alias its own endpoint, off the subscription.
pub const ENDPOINT_ENV_KEYS: [&str; 3] = [
    "ANTHROPIC_BASE_URL",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_API_KEY",
];
/// Lowercase fragments of the error a provider reports when its quota or rate limit is exhausted.
pub const QUOTA_MARKERS: [&str; 10] = [
    "usage limit",
    "limit reached",
    "rate limit",
    "rate_limit",
    "resource_exhausted",
    "quota",
    "too many requests",
    "status 429",
    "http 429",
    "error 429",
];
pub const REASON_COOLDOWN: &str = "cooldown until";
pub const REASON_WINDOW: &str = "subscription window";
