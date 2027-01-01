use serde::Deserialize;
use serde_json::Value;

/// The questions the `clarify` tool call carries as text.
#[derive(Debug, Default, Deserialize)]
pub struct AcpClarifyCard {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub questions: Vec<Value>,
}
