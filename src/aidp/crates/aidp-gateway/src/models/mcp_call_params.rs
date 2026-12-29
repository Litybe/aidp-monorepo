use serde::Serialize;
use serde_json::Value;

/// The `params` of an upstream `tools/call`.
#[derive(Serialize)]
pub struct McpCallParams<'a> {
    pub name: &'a str,
    pub arguments: Value,
}
