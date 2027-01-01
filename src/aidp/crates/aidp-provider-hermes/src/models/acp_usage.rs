use serde::Deserialize;

/// The token counts of one turn.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpUsage {
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub input_tokens: Option<u64>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub output_tokens: Option<u64>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub cached_read_tokens: Option<u64>,
    #[serde(default, deserialize_with = "crate::lenient::field")]
    pub total_tokens: Option<u64>,
}
