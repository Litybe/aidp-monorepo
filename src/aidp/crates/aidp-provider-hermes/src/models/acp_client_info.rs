use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct AcpClientInfo {
    pub name: &'static str,
    pub version: &'static str,
}
