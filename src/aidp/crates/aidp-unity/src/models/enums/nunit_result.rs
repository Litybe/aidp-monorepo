use serde::Serialize;

/// The `result` attribute of a NUnit3 `test-case`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum NunitResult {
    Passed,
    Failed,
    Skipped,
    Inconclusive,
    #[serde(untagged)]
    Other(String),
}

impl From<&str> for NunitResult {
    fn from(value: &str) -> Self {
        match value {
            "Passed" => NunitResult::Passed,
            "Failed" => NunitResult::Failed,
            "Skipped" => NunitResult::Skipped,
            "Inconclusive" => NunitResult::Inconclusive,
            other => NunitResult::Other(other.to_string()),
        }
    }
}
