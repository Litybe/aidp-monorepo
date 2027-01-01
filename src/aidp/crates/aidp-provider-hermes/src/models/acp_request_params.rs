use serde::Deserialize;
use serde_json::Value;

/// The parameters of a request the agent sends.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpRequestParams {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub message: Option<String>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub tool_call: Value,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub options: Vec<Value>,
}
