use serde::Deserialize;
use serde_json::Value;

/// One question of a `clarify` call.
#[derive(Debug, Default, Deserialize)]
pub struct AcpClarifyItem {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub question: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub choices: Vec<Value>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub multi_select: Option<bool>,
}
