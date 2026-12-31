//! Names, limits and texts of the MCP hub and of its upstream client.

use std::time::Duration;

pub const UPSTREAM_PROTOCOL_VERSION: &str = "2025-03-26";
pub const UPSTREAM_CLIENT_NAME: &str = "aidp-hub";
pub const JSON_RPC_VERSION: &str = "2.0";
pub const METHOD_INITIALIZE: &str = "initialize";
pub const METHOD_INITIALIZED: &str = "notifications/initialized";
pub const METHOD_TOOLS_LIST: &str = "tools/list";
pub const METHOD_TOOLS_CALL: &str = "tools/call";
pub const CODE_METHOD_NOT_FOUND: i32 = -32601;
pub const UNSUPPORTED_REQUEST: &str = "unsupported by the hub";

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(60);
pub const CALL_TIMEOUT: Duration = Duration::from_secs(600);
/// How long a killed server is waited for.
pub const REAP_TIMEOUT: Duration = Duration::from_secs(2);
pub const REAP_POLL: Duration = Duration::from_millis(20);
pub const MAX_MESSAGE_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_TOOL_PAGES: usize = 50;
/// Past this many tools, a listing without query leaves the schemas out.
pub const MAX_SCHEMAS: usize = 20;

pub const STDIO_TYPE: &str = "stdio";
/// Arguments that start the hub itself: offered under its own name only.
pub const HUB_ARGS: [&str; 2] = aidp_gateway_sessions::models::constants::mcp_hub::SUBCOMMAND_ARGS;

pub const HEADER_ACCEPT: &str = "Accept";
pub const ACCEPT_BOTH: &str = "application/json, text/event-stream";
pub const HEADER_CONTENT_TYPE: &str = "Content-Type";
pub const CONTENT_TYPE_JSON: &str = "application/json";
pub const CONTENT_TYPE_EVENT_STREAM: &str = "text/event-stream";
pub const HEADER_SESSION: &str = "Mcp-Session-Id";
pub const SSE_DATA_PREFIX: &str = "data:";

pub use aidp_gateway_sessions::models::constants::mcp_hub::SERVER_NAME as HUB_SERVER;
pub const HUB_DISABLED: &str = "the MCP hub is disabled for this session";
pub const UNKNOWN_SERVER: &str = "unknown MCP server";
pub const INACTIVE_SERVER: &str = "MCP server not active (call mcp_enable first)";
pub const MISSING_VARIABLE: &str = "undefined variable";
pub const INCOMPLETE_DEFINITION: &str = "definition without command or url";
pub const LAUNCH_FAILED: &str = "cannot start the server";
pub const CLOSED: &str = "the server closed the connection";
pub const TIMED_OUT: &str = "no reply in time";
pub const TOO_LONG: &str = "reply too long";
pub const HTTP_STATUS: &str = "HTTP status";
pub const HTTP_UNREACHABLE: &str = "server unreachable";
pub const INVALID_REPLY: &str = "invalid reply";

pub const MCP_HUB_SEGMENT: &str = "mcp-hub";
pub const SESSION_MCP_SEGMENT: &str = "mcp";
/// Bus event of a session whose switches changed.
pub const SESSION_MCP_EVENT: &str = "session.mcp";
pub const DENIED_SERVER: &str = "MCP server forbidden in this session";
pub const DENIED_TOOL: &str = "MCP tool forbidden in this session";
pub const INVALID_LIST: &str = "enabled (list of server names) is required";
pub const INVALID_ENABLE: &str = "server is required";
pub use aidp_gateway_sessions::models::constants::mcp_hub::UNITY_SERVER;
pub const WORKFLOWS_SEGMENT: &str = "workflows";
pub const INVALID_OVERRIDE: &str = "expected {\"enabled\": [server] | null}";
pub const UNKNOWN_WORKFLOW: &str = "unknown workflow";
pub const NO_SKILL_ROOT: &str = "the skill root is not configured";
pub const FRAGMENT_KIND: &str = "fragment";
