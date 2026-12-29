use serde::Serialize;
use serde_json::Value;

/// One tool as `tools/list` of the hub declares it.
#[derive(Serialize)]
pub struct HubToolListing {
    pub name: &'static str,
    pub description: &'static str,
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
}
