use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Default)]
pub struct RuntimeEnvironment {
    pub skill_root: Option<PathBuf>,
    pub initial_mcp_configurations:
        BTreeMap<String, aidp_agents::models::mcp_configuration::McpConfiguration>,
    pub child_environment: BTreeMap<String, String>,
    /// Web UI build served on `/`; `None` leaves every non-API path to the API routes.
    pub ui_dir: Option<PathBuf>,
    /// How the embedding model is found and loaded; `None` reads the model folder of the gateway directory.
    pub model_loader: Option<std::sync::Arc<dyn aidp_gateway_runs::model_service::ModelLoader>>,
    /// The MCP servers launches read; `None` gives every session the hub.
    pub mcp_catalog: Option<aidp_gateway_sessions::models::mcp_catalog_reader::McpCatalogReader>,
}
