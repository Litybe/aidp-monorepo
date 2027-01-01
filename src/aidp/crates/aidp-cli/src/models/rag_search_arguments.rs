use crate::models::constants::mcp_rag::DEFAULT_K;
use aidp_memory::models::constants::limits::DEFAULT_SEARCH_BUDGET;
use serde::Deserialize;

fn default_k() -> usize {
    DEFAULT_K
}

fn default_budget() -> usize {
    DEFAULT_SEARCH_BUDGET
}

/// The arguments of the `rag_search` tool.
#[derive(Deserialize)]
pub struct RagSearchArguments {
    pub query: String,
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default = "default_k")]
    pub k: usize,
    #[serde(default = "default_budget")]
    pub budget: usize,
}
