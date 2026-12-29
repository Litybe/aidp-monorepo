/// Why an upstream MCP request failed; the texts carry no url, header or environment value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpUpstreamError {
    /// The connection is unusable and must be opened again.
    Transport(String),
    /// The server answered with a JSON-RPC error.
    Rpc(String),
}

impl std::fmt::Display for McpUpstreamError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Transport(message) | Self::Rpc(message) => formatter.write_str(message),
        }
    }
}
