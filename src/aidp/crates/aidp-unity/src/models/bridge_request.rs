use serde::Serialize;

/// The body of a test request: empty runs the whole suite, `filter` the named tests only.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct BridgeRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<Vec<String>>,
}
