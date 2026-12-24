//! The `rag` MCP server a knowledge run adds to its agent sessions.

pub const SERVER_NAME: &str = "rag";
pub const ALLOWED_TOOL: &str = "mcp__rag__rag_search";
pub const SUBCOMMAND_ARGS: [&str; 2] = ["mcp", "rag"];
pub const PROJECT_FLAG: &str = "--project";
pub const DAEMON_URL_FLAG: &str = "--daemon-url";
