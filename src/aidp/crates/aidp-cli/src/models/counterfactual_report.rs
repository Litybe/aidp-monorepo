use crate::models::counterfactual_row::CounterfactualRow;
use serde::Serialize;

/// The document `aidp cost counterfactual` prints.
#[derive(Serialize)]
pub struct CounterfactualReport<'a> {
    pub pricing_version_used: Option<String>,
    pub results: Vec<CounterfactualRow>,
    pub run_id: &'a str,
    pub warning: &'static str,
}
