use crate::models::code_edge::CodeEdge;
use crate::models::code_node::CodeNode;
use crate::models::enums::graph_action::GraphAction;
use serde::{Deserialize, Serialize};

/// Answer of the code graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphResult {
    pub action: GraphAction,
    pub symbol: String,
    pub nodes: Vec<CodeNode>,
    pub edges: Vec<CodeEdge>,
    /// Node ids from the symbol to the target of a `path` query.
    pub paths: Vec<Vec<String>>,
    /// True when a limit hid part of the answer.
    pub truncated: bool,
}
