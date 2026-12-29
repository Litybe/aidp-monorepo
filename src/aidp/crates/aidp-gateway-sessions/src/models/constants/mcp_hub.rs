//! The MCP hub server every agent session gets, and the daemon document of its switches.

pub const STORE_FILE: &str = "mcp-hub.json";
/// The name the hub is declared under: its tools read `mcp__hub__mcp_call`.
pub const SERVER_NAME: &str = "hub";
pub const SUBCOMMAND_ARGS: [&str; 2] = ["mcp", "hub"];
pub const SESSION_FLAG: &str = "--session";
pub const CWD_FLAG: &str = "--cwd";
pub const DAEMON_URL_FLAG: &str = "--daemon-url";
/// The only server active without being asked for.
pub const DEFAULT_ACTIVE_SERVER: &str = "aidp-rag";
pub const ALLOWED_TOOLS: [&str; 3] = [
    "mcp__hub__mcp_search",
    "mcp__hub__mcp_call",
    "mcp__hub__mcp_enable",
];
/// In a deny list, every tool of the server.
pub const ALL_TOOLS: &str = "*";
