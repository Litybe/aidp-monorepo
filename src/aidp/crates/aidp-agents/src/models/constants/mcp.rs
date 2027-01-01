pub const INVALID_CONFIGURATION: &str = "invalid MCP configuration";
pub const CONFIGURATION_DEBUG: &str = "McpConfiguration { <redacted> }";
pub const SERVER_DEBUG: &str = "McpServerConfig { <redacted> }";
pub const HTTP_SCHEME: &str = "http://";
pub const HTTPS_SCHEME: &str = "https://";
/// In `${NAME:-default}`, what separates the name from the value used when it is unknown.
pub const VARIABLE_DEFAULT: &str = ":-";
/// The name the AIDP hub is declared under: its tools read `mcp__hub__mcp_call`.
pub const HUB_SERVER_NAME: &str = "hub";
