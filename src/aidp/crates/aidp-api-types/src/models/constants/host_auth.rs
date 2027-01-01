//! Login variables of a host Claude Code session, shared by the daemon's provider and the Desk.

/// Inherited from a host Claude Code session; they override a provider's own `ANTHROPIC_*` credentials.
pub const HOST_AUTH_ENV: [&str; 6] = [
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_SDK_HAS_HOST_AUTH_REFRESH",
    "CLAUDE_CODE_ACCOUNT_UUID",
    "CLAUDE_CODE_ORGANIZATION_UUID",
    "CLAUDE_CODE_USER_EMAIL",
    "CLAUDE_CODE_ENTRYPOINT",
];
