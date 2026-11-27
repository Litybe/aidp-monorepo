use serde::Deserialize;
use serde_json::{Map, Value};

/// One rule of a `PUT`; its conditions are checked key by key to name the one at fault.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RuleInput {
    pub name: String,
    pub when: Map<String, Value>,
    #[serde(rename = "use")]
    pub use_chain: Vec<String>,
}
