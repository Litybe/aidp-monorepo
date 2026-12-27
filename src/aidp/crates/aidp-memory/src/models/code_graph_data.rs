use crate::models::code_edge::CodeEdge;
use crate::models::code_node::CodeNode;

/// Nodes and edges read from one graph file, before they are stored.
#[derive(Debug, Default)]
pub struct CodeGraphData {
    pub nodes: Vec<CodeNode>,
    pub edges: Vec<CodeEdge>,
}
