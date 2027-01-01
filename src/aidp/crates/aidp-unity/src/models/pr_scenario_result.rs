use super::enums::NunitResult;
use serde::Serialize;

/// The first-pass result of one test case of an issue criterion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrScenarioResult {
    pub issue: u64,
    pub criterion: u64,
    pub scenario: String,
    pub result: NunitResult,
}
