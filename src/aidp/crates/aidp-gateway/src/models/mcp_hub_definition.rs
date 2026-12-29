use aidp_agents::McpServerConfig;

/// One upstream server read from the harness configs, variables expanded.
pub struct McpHubDefinition {
    pub config: McpServerConfig,
    /// Why it cannot be started.
    pub problem: Option<String>,
}
