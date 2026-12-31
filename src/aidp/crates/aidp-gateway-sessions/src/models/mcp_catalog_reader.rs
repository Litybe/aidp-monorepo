use aidp_agents::McpServerConfig;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// The usable MCP servers of a session working in a folder, by name.
pub type McpCatalogReader = Arc<dyn Fn(&Path) -> BTreeMap<String, McpServerConfig> + Send + Sync>;
