use serde::Serialize;

use crate::models::constants::hermes_acp::JSON_RPC_VERSION;

/// A JSON-RPC notification the client sends: no id, no reply.
#[derive(Debug, Serialize)]
pub struct AcpNotification<P> {
    pub jsonrpc: &'static str,
    pub method: &'static str,
    pub params: P,
}

impl<P> AcpNotification<P> {
    pub fn new(method: &'static str, params: P) -> Self {
        Self {
            jsonrpc: JSON_RPC_VERSION,
            method,
            params,
        }
    }
}
