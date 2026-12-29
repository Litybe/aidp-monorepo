use super::acp_env_variable::AcpEnvVariable;
use serde::Serialize;

/// A stdio server of `session/new` and `session/load`.
#[derive(Serialize)]
pub struct AcpMcpServer {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<AcpEnvVariable>,
}
