use serde::Serialize;

/// Empty marker: the client renders form elicitations.
#[derive(Debug, Serialize)]
pub struct AcpFormElicitationCapabilities {}
