use aidp_util::text::MILLION;
use serde::{Deserialize, Serialize};

/// Token counters reported by a provider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenUsage {
    pub input: u64,
    pub output: u64,
    pub cache_creation: u64,
    pub cache_read: u64,
}

impl TokenUsage {
    /// Every counter added up.
    pub fn total(&self) -> u64 {
        self.input + self.output + self.cache_creation + self.cache_read
    }

    pub fn add(&mut self, other: &TokenUsage) {
        self.input += other.input;
        self.output += other.output;
        self.cache_creation += other.cache_creation;
        self.cache_read += other.cache_read;
    }
}

/// USD for `tokens` at a `rate` given per million tokens.
pub fn per_million(tokens: u64, rate: f64) -> f64 {
    tokens as f64 * rate / MILLION as f64
}

#[cfg(test)]
#[path = "../../tests/unit/token_usage_tests.rs"]
mod tests;
