use super::enums::NunitResult;

/// One `test-case` of a NUnit3 result file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NunitCase {
    pub full_name: String,
    pub result: NunitResult,
    /// The `failure` message, when the case has one.
    pub message: Option<String>,
}
