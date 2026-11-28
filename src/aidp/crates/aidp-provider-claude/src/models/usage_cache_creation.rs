use serde::Deserialize;

/// The per-lifetime cache-write split of a transcript usage block.
#[derive(Deserialize, Default, Clone)]
pub struct UsageCacheCreation {
    #[serde(default)]
    pub ephemeral_5m_input_tokens: u64,
    #[serde(default)]
    pub ephemeral_1h_input_tokens: u64,
}
