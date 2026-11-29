use super::usage_cache_creation::UsageCacheCreation;
use serde::Deserialize;

/// The `usage` object of one transcript message.
#[derive(Deserialize, Default, Clone)]
pub struct UsageBlock {
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default)]
    pub cache_creation_input_tokens: u64,
    #[serde(default)]
    pub cache_read_input_tokens: u64,
    #[serde(default)]
    pub cache_creation: Option<UsageCacheCreation>,
}
