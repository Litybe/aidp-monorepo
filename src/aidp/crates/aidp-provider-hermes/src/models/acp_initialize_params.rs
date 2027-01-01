use serde::Serialize;

use super::acp_client_capabilities::AcpClientCapabilities;
use super::acp_client_info::AcpClientInfo;
use super::acp_elicitation_capabilities::AcpElicitationCapabilities;
use super::acp_form_elicitation_capabilities::AcpFormElicitationCapabilities;
use super::acp_fs_capabilities::AcpFsCapabilities;
use crate::models::constants::hermes_acp::{CLIENT_NAME, CLIENT_VERSION, PROTOCOL_VERSION};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpInitializeParams {
    pub protocol_version: u32,
    pub client_capabilities: AcpClientCapabilities,
    pub client_info: AcpClientInfo,
}

impl AcpInitializeParams {
    /// What aidp declares to `hermes acp`: form elicitation, no file system nor terminal.
    pub fn aidp() -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            client_capabilities: AcpClientCapabilities {
                fs: AcpFsCapabilities {
                    read_text_file: false,
                    write_text_file: false,
                },
                terminal: false,
                elicitation: AcpElicitationCapabilities {
                    form: AcpFormElicitationCapabilities {},
                },
            },
            client_info: AcpClientInfo {
                name: CLIENT_NAME,
                version: CLIENT_VERSION,
            },
        }
    }
}
