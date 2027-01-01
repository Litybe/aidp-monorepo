use aidp_agents::models::constants::json_rpc::JSON_RPC_VERSION;
use serde::Serialize;

/// A JSON-RPC request the client sends to `hermes acp`.
#[derive(Debug, Serialize)]
pub struct AcpRequest<P> {
    pub jsonrpc: &'static str,
    pub id: u64,
    pub method: &'static str,
    pub params: P,
}

impl<P> AcpRequest<P> {
    pub fn new(id: u64, method: &'static str, params: P) -> Self {
        Self {
            jsonrpc: JSON_RPC_VERSION,
            id,
            method,
            params,
        }
    }
}
