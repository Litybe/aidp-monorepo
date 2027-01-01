use serde::Deserialize;
use serde_json::Value;

/// The schema of the `answer` property of an elicitation.
#[derive(Debug, Default, Deserialize)]
pub struct AcpAnswerSchema {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    #[serde(rename = "type")]
    pub kind: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    #[serde(rename = "enum")]
    pub choices: Vec<Value>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub items: Option<Box<AcpAnswerSchema>>,
}
