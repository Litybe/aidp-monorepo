//! Environment variables that decide which account and endpoint a Claude Code child talks to.

/// Set to `1` to let the child inherit an API key instead of the CLI login.
pub const ALLOW_API_KEY_ENV: &str = "AIDP_ALLOW_API_KEY";
pub const ALLOW_API_KEY_ENABLED: &str = "1";
pub const ANTHROPIC_BASE_URL_ENV: &str = "ANTHROPIC_BASE_URL";
pub const ANTHROPIC_API_KEY_ENV: &str = "ANTHROPIC_API_KEY";
pub const ANTHROPIC_AUTH_TOKEN_ENV: &str = "ANTHROPIC_AUTH_TOKEN";
/// Credentials the child would otherwise inherit from the daemon's environment.
pub const CREDENTIAL_ENV: [&str; 2] = [ANTHROPIC_API_KEY_ENV, ANTHROPIC_AUTH_TOKEN_ENV];
/// Setting any of these gives a provider entry an endpoint or credential of its own.
pub const ENDPOINT_ENV: [&str; 3] = [
    ANTHROPIC_BASE_URL_ENV,
    ANTHROPIC_API_KEY_ENV,
    ANTHROPIC_AUTH_TOKEN_ENV,
];
/// Names the directory holding a Claude Code login: an entry that sets it uses another account.
pub const CLAUDE_CONFIG_DIR_ENV: &str = "CLAUDE_CONFIG_DIR";
/// Name prefixes only a provider entry may set: endpoint, credentials, cloud backend and auth skips.
pub const RESERVED_ENV_PREFIXES: [&str; 3] =
    ["ANTHROPIC_", "CLAUDE_CODE_USE_", "CLAUDE_CODE_SKIP_"];
/// Names only a provider entry may set, besides the host session login variables.
pub const RESERVED_ENV_NAMES: [&str; 2] = [CLAUDE_CONFIG_DIR_ENV, "AWS_BEARER_TOKEN_BEDROCK"];
