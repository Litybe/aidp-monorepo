use serde::Serialize;

use super::acp_elicitation_capabilities::AcpElicitationCapabilities;
use super::acp_fs_capabilities::AcpFsCapabilities;

/// What the client offers the agent: nothing, Hermes reads and runs everything itself.
#[derive(Debug, Serialize)]
pub struct AcpClientCapabilities {
    pub fs: AcpFsCapabilities,
    pub terminal: bool,
    pub elicitation: AcpElicitationCapabilities,
}
