use crate::models::enums::graph_edge_kind::GraphEdgeKind;

/// A decoded SCIP `SymbolInformation`.
#[derive(Debug, Default)]
pub struct ScipSymbol {
    pub symbol: String,
    pub kind: u64,
    pub display_name: String,
    pub signature: String,
    pub relationships: Vec<(String, GraphEdgeKind)>,
}
