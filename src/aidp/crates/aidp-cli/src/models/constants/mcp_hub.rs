//! Names, texts and tool declarations of the `aidp mcp hub` server.

use crate::models::tool_spec::ToolSpec;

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
        description: "Call one tool of an active MCP server; its reply is returned unchanged.",
        schema: r#"{"type":"object","properties":{"server":{"type":"string"},"tool":{"type":"string"},"arguments":{"type":"object","description":"Arguments matching the tool input schema."}},"required":["server","tool"]}"#,
    },
    ToolSpec {
        name: TOOL_ENABLE,
        description: "Activate an MCP server for this session.",
        schema: r#"{"type":"object","properties":{"server":{"type":"string"}},"required":["server"]}"#,
    },
];
