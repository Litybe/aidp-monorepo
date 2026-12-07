use serde::Serialize;

use super::acp_client_capabilities::AcpClientCapabilities;
use super::acp_client_info::AcpClientInfo;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpInitializeParams {
    pub protocol_version: u32,
    pub client_capabilities: AcpClientCapabilities,
    pub client_info: AcpClientInfo,
}
