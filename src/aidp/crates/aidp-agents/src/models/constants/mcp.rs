pub const INVALID_CONFIGURATION: &str = "invalid MCP configuration";
pub const CONFIGURATION_DEBUG: &str = "McpConfiguration { <redacted> }";
pub const SERVER_DEBUG: &str = "McpServerConfig { <redacted> }";
pub const HTTP_SCHEME: &str = "http://";
pub const HTTPS_SCHEME: &str = "https://";
/// The name the AIDP hub is declared under: its tools read `mcp__hub__mcp_call`.
pub const HUB_SERVER_NAME: &str = "hub";
/// The name the AIDP code and vault search server is declared under.
pub const RAG_SERVER_NAME: &str = "aidp-rag";

/// Keys of the MCP configuration files the CLIs read.
pub const SERVERS_KEY: &str = "mcpServers";
pub const TYPE_KEY: &str = "type";
pub const COMMAND_KEY: &str = "command";
pub const ARGS_KEY: &str = "args";
pub const ENV_KEY: &str = "env";
pub const URL_KEY: &str = "url";
pub const SERVER_URL_KEY: &str = "serverUrl";
pub const HEADERS_KEY: &str = "headers";
pub const ANTIGRAVITY_CONFIG_FILE: &str = "mcp_config.json";
