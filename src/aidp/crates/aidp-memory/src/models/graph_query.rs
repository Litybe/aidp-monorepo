use crate::models::enums::graph_action::GraphAction;
use serde::{Deserialize, Serialize};

/// One question to the code graph of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphQuery {
    pub project: String,
    pub action: GraphAction,
    pub symbol: String,
    /// End of a `path` query.
    pub target: Option<String>,
    pub depth: usize,
    pub limit: usize,
}
