//! Files, keys and limits read by the agent tools route.

pub const AGENT_TOOLS_SEGMENT: &str = "agent-tools";
pub const CWD_QUERY: &str = "cwd";
pub const CLAUDE_SETTINGS_FILES: [&str; 2] = ["settings.json", "settings.local.json"];
pub const HERMES_CACHE_DIR: &str = "cache";
pub const HERMES_SCHEMA_CACHE_FILE: &str = "mcp_schema_cache.json";
pub const HERMES_ENV_FILE: &str = ".env";
pub const KEY_SERVER_URL: &str = aidp_agents::models::constants::mcp::SERVER_URL_KEY;
pub const KEY_ENABLED: &str = "enabled";
pub const MAX_SKILL_DEPTH: usize = 4;
pub const HOME_PREFIX: &str = "~";
pub const MISSING_VARIABLE: &str = "Variable absente de l'environnement :";
pub const PENDING_APPROVAL: &str = "En attente d'approbation dans Claude";
/// Stands for what the daemon keeps to itself.
pub const HIDDEN: &str = "…";
pub const SCHEME_SEPARATOR: &str = "://";
pub const MAX_NAME_LENGTH: usize = 80;
pub const ENDPOINT_SEGMENTS: &[&str] = &["mcp", "sse", "api", "v1", "v2"];
pub const PACKAGE_RUNNERS: &[&str] = &["npx", "uvx", "bunx", "pipx"];
pub const RUNNER_SWITCHES: &[&str] = &["-y", "--yes", "-q", "--quiet"];
pub const SCRIPT_SUFFIXES: &[&str] = &[
    ".js", ".mjs", ".cjs", ".ts", ".py", ".ps1", ".sh", ".cmd", ".bat", ".exe", ".jar",
];
