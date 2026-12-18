use serde::Deserialize;

/// One failed test of a bridge result.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct BridgeFailure {
    pub name: String,
    pub message: Option<String>,
    pub stack: Option<String>,
}
