use aidp_agents::models::constants::json_rpc::JSON_RPC_VERSION;
use serde::Serialize;
use serde_json::Value;

use super::acp_error_body::AcpErrorBody;

/// The error reply to a request of the viewer.
#[derive(Debug, Serialize)]
pub struct AcpErrorResponse {
    pub jsonrpc: &'static str,
    pub id: Value,
    pub error: AcpErrorBody,
}

impl AcpErrorResponse {
    pub fn new(id: Value, code: i64, message: &str) -> Self {
        Self {
            jsonrpc: JSON_RPC_VERSION,
            id,
            error: AcpErrorBody {
                code,
                message: message.to_string(),
            },
        }
    }
}
