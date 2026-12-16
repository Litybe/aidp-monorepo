/// One tool of an MCP server: its name, its description for the model and its JSON input schema.
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub schema: &'static str,
}
