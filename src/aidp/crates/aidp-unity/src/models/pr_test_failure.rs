use serde::Serialize;

/// A test that did not pass, with its first-pass message when the logs are there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrTestFailure {
    pub name: String,
    pub message: Option<String>,
}
