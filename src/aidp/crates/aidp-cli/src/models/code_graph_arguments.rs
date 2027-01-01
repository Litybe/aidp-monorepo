use aidp_memory::models::enums::graph_action::GraphAction;
use serde::Deserialize;

/// The arguments of the `code_graph` tool.
#[derive(Deserialize)]
pub struct CodeGraphArguments {
    pub action: GraphAction,
    pub symbol: String,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub depth: Option<usize>,
    #[serde(default)]
    pub limit: Option<usize>,
}
