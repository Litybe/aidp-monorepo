use aidp_agents::models::mcp_configuration::McpConfiguration;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// Runtime-only definitions; published snapshots survive replacement of their public identifier.
#[derive(Default)]
pub struct McpConfigurationRegistry {
    pub configurations: Mutex<BTreeMap<String, Arc<McpConfiguration>>>,
}
