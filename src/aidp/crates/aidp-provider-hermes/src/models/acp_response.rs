use aidp_agents::models::constants::json_rpc::JSON_RPC_VERSION;
use serde::Serialize;
use serde_json::Value;

/// The success reply to a request of the viewer, whose `id` it repeats.
#[derive(Debug, Serialize)]
pub struct AcpResponse<R> {
    pub jsonrpc: &'static str,
    pub id: Value,
    pub result: R,
}

impl<R> AcpResponse<R> {
    pub fn new(id: Value, result: R) -> Self {
        Self {
            jsonrpc: JSON_RPC_VERSION,
            id,
            result,
        }
    }
}
