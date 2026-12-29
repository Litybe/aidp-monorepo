use serde::Serialize;

#[derive(Serialize)]
pub struct McpClientInfo {
    pub name: &'static str,
    pub version: &'static str,
}
