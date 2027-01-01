use serde::Serialize;
use serde_json::Value;

/// One tool as `tools/list` declares it.
#[derive(Serialize)]
pub struct ToolListing {
    pub name: &'static str,
    pub description: &'static str,
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
}
