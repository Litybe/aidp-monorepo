use serde::Serialize;

/// The `error` member of a JSON-RPC 2.0 response.
#[derive(Serialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
}
