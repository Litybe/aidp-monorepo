use serde::Deserialize;

/// Token counters of a `result` event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct HermesTokens {
    #[serde(default)]
    pub input: u64,
    #[serde(default)]
    pub output: u64,
    #[serde(default)]
    pub cache_read: u64,
    #[serde(default)]
    pub cache_write: u64,
}
