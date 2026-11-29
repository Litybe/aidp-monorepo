use serde::Deserialize;

/// Token and time counters of a `result` event; `input` excludes the cached tokens.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct GeminiStats {
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default)]
    pub cached: u64,
    #[serde(default)]
    pub input: Option<u64>,
    #[serde(default)]
    pub duration_ms: u64,
}

impl GeminiStats {
    /// Input tokens that were not served from the cache.
    pub fn fresh_input(&self) -> u64 {
        self.input
            .unwrap_or_else(|| self.input_tokens.saturating_sub(self.cached))
    }
}
