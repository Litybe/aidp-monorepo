use crate::models::enums::GraphEdgeKind;
use serde::{Deserialize, Serialize};

/// A directed dependency between two symbols.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeEdge {
    pub source_id: String,
    pub target_id: String,
    pub kind: GraphEdgeKind,
}
