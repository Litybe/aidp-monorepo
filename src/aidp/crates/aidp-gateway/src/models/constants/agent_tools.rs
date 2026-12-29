//! Files, keys and limits read by the agent tools route.

pub const AGENT_TOOLS_SEGMENT: &str = "agent-tools";
pub const CWD_QUERY: &str = "cwd";
pub const GEMINI_DIR: &str = ".gemini";
pub const GEMINI_CONFIG_DIR: &str = "config";
pub const ANTIGRAVITY_MCP_FILE: &str = "mcp_config.json";
pub const CLAUDE_SETTINGS_FILES: [&str; 2] = ["settings.json", "settings.local.json"];
pub const HERMES_CACHE_DIR: &str = "cache";
pub const HERMES_SCHEMA_CACHE_FILE: &str = "mcp_schema_cache.json";
pub const HERMES_ENV_FILE: &str = ".env";
pub const KEY_SERVER_URL: &str = "serverUrl";
pub const KEY_ENABLED: &str = "enabled";
pub const KEY_ENABLED_MCPJSON: &str = "enabledMcpjsonServers";
pub const KEY_DISABLED_MCPJSON: &str = "disabledMcpjsonServers";
pub const KEY_ENABLE_ALL_MCPJSON: &str = "enableAllProjectMcpServers";
pub const KEY_TOOLS: &str = "tools";
pub const KEY_EXTERNAL_DIRS: &str = "external_dirs";
pub const MAX_SKILL_DEPTH: usize = 4;
pub const HOME_PREFIX: &str = "~";
pub const VARIABLE_OPEN: &str = "${";
pub const VARIABLE_CLOSE: char = '}';
pub const VARIABLE_DEFAULT: &str = ":-";
pub const MISSING_VARIABLE: &str = "Variable absente de l'environnement :";
pub const PENDING_APPROVAL: &str = "En attente d'approbation dans Claude";
pub const REFUSED_SERVER: &str = "Refusé dans Claude";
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
