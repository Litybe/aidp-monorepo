use std::time::Duration;

/// Lowercase phrases of the messages Claude Code ends a turn with when a usage window is exhausted.
pub const QUOTA_MARKERS: &[&str] = &[
    "hour limit reached",
    "weekly limit reached",
    "session limit reached",
    "opus limit reached",
];

/// The usage route of an alias's own endpoint and the variables that name it and its key.
pub const BASE_URL_ENV: &str = "ANTHROPIC_BASE_URL";
pub const KEY_ENVS: [&str; 2] = ["ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_API_KEY"];
pub const USAGE_PATH: &str = "/v1/usage";
pub const HTTP_TIMEOUT: Duration = Duration::from_secs(5);
pub const STATUS_UNAUTHORIZED: u16 = 401;
pub const STATUS_FORBIDDEN: u16 = 403;
pub const ERROR_NO_KEY: &str = "no API key resolved for the gateway";
pub const ERROR_REFUSED: &str = "usage refused: the gateway needs its unified API key";
