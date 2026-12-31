use std::collections::{BTreeMap, BTreeSet};

/// What a session may use right now.
#[derive(Debug, Clone, Default)]
pub struct McpHubGrants {
    pub active: BTreeSet<String>,
    pub denied_tools: BTreeMap<String, Vec<String>>,
    /// The user switched the hub itself off: every tool refuses.
    pub hub_disabled: bool,
}
