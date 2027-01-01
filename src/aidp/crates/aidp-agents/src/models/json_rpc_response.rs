use super::constants::json_rpc::JSON_RPC_VERSION;
use super::json_rpc_error::JsonRpcError;
use serde::Serialize;
use serde_json::Value;

/// One JSON-RPC 2.0 response: a `result` or an `error`, never both.
#[derive(Debug, Serialize)]
pub struct JsonRpcResponse<R = Value> {
    pub jsonrpc: &'static str,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<R>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

impl<R> JsonRpcResponse<R> {
    pub fn result(id: Value, result: R) -> Self {
        Self {
            jsonrpc: JSON_RPC_VERSION,
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn error(id: Value, code: impl Into<i64>, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: JSON_RPC_VERSION,
            id,
            result: None,
            error: Some(JsonRpcError {
                code: code.into(),
                message: message.into(),
            }),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/json_rpc_response_tests.rs"]
mod tests;
