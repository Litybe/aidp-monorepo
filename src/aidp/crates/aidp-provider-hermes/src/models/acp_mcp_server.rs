use super::acp_env_variable::AcpEnvVariable;
use serde::Serialize;

/// A server of `session/new` and `session/load`: stdio with its command, or HTTP with its URL.
#[derive(Serialize)]
pub struct AcpMcpServer {
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub transport: Option<&'static str>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<Vec<AcpEnvVariable>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headers: Option<Vec<AcpEnvVariable>>,
}
