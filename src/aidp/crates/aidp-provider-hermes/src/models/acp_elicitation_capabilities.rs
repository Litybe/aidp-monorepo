use serde::Serialize;

use super::acp_form_elicitation_capabilities::AcpFormElicitationCapabilities;

#[derive(Debug, Serialize)]
pub struct AcpElicitationCapabilities {
    pub form: AcpFormElicitationCapabilities,
}
