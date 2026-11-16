use serde::Deserialize;
use serde_json::Value;

/// The `params` of a `tools/call` request.
#[derive(Deserialize)]
pub struct ToolCallParams {
    pub name: String,
    #[serde(default)]
    pub arguments: Value,
}
