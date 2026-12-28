use crate::models::scip_occurrence::ScipOccurrence;
use crate::models::scip_symbol::ScipSymbol;

/// A decoded SCIP `Document`.
#[derive(Debug, Default)]
pub struct ScipDocument {
    pub relative_path: String,
    pub occurrences: Vec<ScipOccurrence>,
    pub symbols: Vec<ScipSymbol>,
}
