use serde::Serialize;

/// Where an MCP server shown to the UI is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum McpServerSource {
    /// The `.mcp.json` of a registered project.
    Project,
    /// The `.mcp.json` of the daemon directory.
    Workspace,
    /// Only the registry of the running daemon.
    Runtime,
}
