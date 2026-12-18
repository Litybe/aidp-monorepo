use serde::Serialize;
use serde_json::Value;

/// The content of an accepted elicitation: a string, or an array of strings for a multi-select.
#[derive(Debug, Serialize)]
pub struct AcpElicitationAnswer {
    pub answer: Value,
}
