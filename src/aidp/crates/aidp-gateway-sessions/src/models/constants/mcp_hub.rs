//! The MCP hub server every agent session gets, and the daemon document of its switches.

pub const STORE_FILE: &str = "mcp-hub.json";
pub use aidp_agents::models::constants::mcp::HUB_SERVER_NAME as SERVER_NAME;
pub const SUBCOMMAND_ARGS: [&str; 2] = ["mcp", "hub"];
pub const SESSION_FLAG: &str = "--session";
pub const CWD_FLAG: &str = "--cwd";
pub const DAEMON_URL_FLAG: &str = "--daemon-url";
/// With the hub itself, the only server active without being asked for.
pub const DEFAULT_ACTIVE_SERVER: &str = "aidp-rag";
pub const ALLOWED_TOOLS: [&str; 3] = [
    "mcp__hub__mcp_search",
    "mcp__hub__mcp_call",
    "mcp__hub__mcp_enable",
];
/// The one tool that changes nothing: all a plan-mode session gets without asking.
pub const SEARCH_TOOL: &str = ALLOWED_TOOLS[0];
/// The editor of the project checkout: never in a lane.
pub const UNITY_SERVER: &str = "unity-mcp";
/// A flow or pipeline id with this `-` segment is art work.
pub const ART_KIND: &str = "art";
pub const ART_SERVERS: [&str; 2] = ["aseprite", "pixellab"];
/// A flow or pipeline id with this `-` segment is audio work.
pub const AUDIO_KIND: &str = "audio";
pub const AUDIO_SERVERS: [&str; 1] = ["pixellab"];
pub const ID_SEPARATOR: char = '-';
pub const PIPELINE_TEMPLATES_DIR: &str = "templates";
pub const PROJECT_PIPELINES_DIR: &str = ".aidp/pipeline/flow";
/// In a deny list, every tool of the server.
pub const ALL_TOOLS: &str = "*";
/// Allow rule of every tool of a server plugged straight into a session.
pub const SERVER_RULE_PREFIX: &str = "mcp__";
