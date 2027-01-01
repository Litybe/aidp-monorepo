use serde::Serialize;

/// What the run would have cost on one baseline.
#[derive(Serialize)]
pub struct CounterfactualRow {
    pub actual: f64,
    pub baseline: String,
    pub counterfactual: f64,
    pub interpretation: String,
    pub savings: f64,
    pub savings_pct: f64,
}
