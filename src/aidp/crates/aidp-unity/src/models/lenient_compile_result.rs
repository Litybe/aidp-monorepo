use super::lenient::or_default;
use serde::Deserialize;

/// A compile result as the reports read it: each field of another type counts as absent.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct LenientCompileResult {
    #[serde(deserialize_with = "or_default")]
    pub ok: bool,
    /// As written by the editor; [`super::CompileError`] reads one.
    #[serde(deserialize_with = "or_default")]
    pub errors: Vec<serde_json::Value>,
    #[serde(deserialize_with = "or_default")]
    pub warnings: u64,
    #[serde(deserialize_with = "or_default")]
    pub duration_ms: u64,
}
