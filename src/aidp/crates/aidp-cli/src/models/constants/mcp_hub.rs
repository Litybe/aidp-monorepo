//! Names, texts and tool declarations of the `aidp mcp hub` server.

use crate::models::tool_spec::ToolSpec;
use std::time::Duration;

pub const SERVER_NAME: &str = "aidp-hub";
pub const TOOL_SEARCH: &str = "mcp_search";
pub const TOOL_CALL: &str = "mcp_call";
pub const TOOL_ENABLE: &str = "mcp_enable";
pub const TOOLS: [ToolSpec; 3] = [
    ToolSpec {
        name: TOOL_SEARCH,
        description: "List the MCP servers behind this hub with their state, and the tools and input schemas of the active ones. Without arguments: servers only. `server` lists its tools; `query` searches tool names and descriptions.",
        schema: r#"{"type":"object","properties":{"query":{"type":"string","description":"Words that must all appear in a tool name or description."},"server":{"type":"string","description":"Restrict to this server."}}}"#,
    },
    ToolSpec {
        name: TOOL_CALL,
        description: "Call one tool of an active MCP server; its reply is returned unchanged. A name written mcp__<server>__<tool> in instructions means mcp_call(server, tool), after mcp_enable(server) when it is not active.",
        schema: r#"{"type":"object","properties":{"server":{"type":"string"},"tool":{"type":"string"},"arguments":{"type":"object","description":"Arguments matching the tool input schema."}},"required":["server","tool"]}"#,
    },
    ToolSpec {
        name: TOOL_ENABLE,
        description: "Activate an MCP server for this session.",
        schema: r#"{"type":"object","properties":{"server":{"type":"string"}},"required":["server"]}"#,
    },
];

pub const SESSIONS_PATH: &str = "/api/sessions";
pub const SESSION_MCP_PATH: &str = "/mcp";
pub const DEFAULTS_PATH: &str = "/api/mcp-hub";
pub const HEADER_AUTHORIZATION: &str = "Authorization";
pub const DAEMON_TIMEOUT: Duration = Duration::from_secs(15);
pub const DAEMON_UNAVAILABLE: &str = "cannot read the MCP switches";
/// How much of a refusal of the daemon reaches the model.
pub const DAEMON_ERROR_CHARS: usize = 500;
