use serde::Deserialize;
use serde_json::Value;

/// What `hermes usage --json` prints.
#[derive(Debug, Default, Deserialize)]
pub struct HermesUsageOutput {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub provider: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub title: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub fetched_at: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub windows: Vec<Value>,
}
