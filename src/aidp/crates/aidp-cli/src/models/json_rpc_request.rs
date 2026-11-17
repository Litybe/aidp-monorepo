use serde::Deserialize;
use serde_json::Value;

/// One JSON-RPC 2.0 request or notification; a notification has no `id`.
#[derive(Deserialize)]
pub struct JsonRpcRequest {
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}
