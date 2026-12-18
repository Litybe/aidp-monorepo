use serde::Deserialize;

/// The result file of one compile request.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct CompileResult {
    pub ok: bool,
    pub errors: Vec<serde_json::Value>,
}
