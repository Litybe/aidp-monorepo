/// A refused MCP server request, shown to the caller as a bad request.
#[derive(Debug)]
pub struct McpServerInvalid(pub &'static str);

impl std::fmt::Display for McpServerInvalid {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.0)
    }
}

impl std::error::Error for McpServerInvalid {}
