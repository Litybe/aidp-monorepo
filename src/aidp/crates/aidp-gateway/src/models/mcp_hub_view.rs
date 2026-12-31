use super::mcp_catalog_server::McpCatalogServer;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The catalog with the switches of the defaults or of one session.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct McpHubView {
    pub servers: Vec<McpCatalogServer>,
    /// Forbidden tools by server; `*` or an empty list forbids the whole server.
    #[serde(default)]
    pub denied_tools: BTreeMap<String, Vec<String>>,
    /// AIDP picks the MCP servers of the session, through the hub or direct; false for the defaults.
    #[serde(default)]
    pub hub: bool,
}
