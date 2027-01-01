use serde::Serialize;

/// Whether the providers file could be read.
#[derive(Serialize)]
pub struct ProvidersConfigStatus {
    pub ok: bool,
    pub error: Option<String>,
}
