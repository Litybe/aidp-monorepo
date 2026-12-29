//! Where the hub reads what its session may use: asked again at every call.

use crate::models::mcp_hub_grants::McpHubGrants;

pub trait McpHubSession {
    fn grants(&self) -> Result<McpHubGrants, String>;
    fn enable(&self, server: &str) -> Result<(), String>;
}
