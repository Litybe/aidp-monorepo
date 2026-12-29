use aidp_agents::McpTransport;
use serde::{Deserialize, Serialize};

/// One server the hub can serve: never its url, headers or environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct McpCatalogServer {
    pub name: String,
    pub transport: McpTransport,
    pub active: bool,
    pub denied: bool,
}
