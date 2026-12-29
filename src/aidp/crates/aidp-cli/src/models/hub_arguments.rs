use serde::Deserialize;
use serde_json::Value;

/// The arguments of every `aidp mcp hub` tool; each tool reads the fields it declares.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct HubArguments {
    pub query: Option<String>,
    pub server: Option<String>,
    pub tool: Option<String>,
    pub arguments: Value,
}
