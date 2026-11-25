use crate::models::constants::settings_memory::{
    DEFAULT_BUSY_TIMEOUT_MS, DEFAULT_CODE_MAX_CHARS, DEFAULT_DEDUP_SIMILARITY, DEFAULT_HOOK_K,
    DEFAULT_HOOK_MAX_CHARS, DEFAULT_MARKDOWN_MAX_CHARS, DEFAULT_MARKDOWN_OVERLAP_CHARS,
    DEFAULT_MAX_FILE_BYTES, DEFAULT_MMR_LAMBDA, DEFAULT_STALE_AFTER_DAYS,
    DEFAULT_VECTOR_CACHE_IDLE_MINUTES, DEFAULT_VECTOR_CACHE_MAX_BYTES,
    DEFAULT_VECTOR_CACHE_MAX_MATRICES,
};
use crate::models::constants::settings_network::SETTINGS_MAX_SECONDS;
use crate::models::source_weights::SourceWeights;
use crate::settings::{millis, minutes, ratio};
use serde::{Deserialize, Serialize};
use std::time::Duration;

const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

/// `memory:` section: chunking, retrieval and cache limits; chunk sizes apply to files indexed afterwards.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemorySettings {
    pub markdown_max_chars: usize,
    pub markdown_overlap_chars: usize,
    pub code_max_chars: usize,
    pub max_file_bytes: u64,
    pub stale_after_days: i64,
    pub mmr_lambda: f64,
    pub dedup_similarity: f64,
    pub busy_timeout_ms: u64,
    pub vector_cache_max_bytes: usize,
    pub vector_cache_max_matrices: usize,
    pub vector_cache_idle_minutes: u64,
    pub hook_max_chars: usize,
    pub hook_k: usize,
    pub source_weights: SourceWeights,
}

impl MemorySettings {
    pub fn markdown_max_chars(&self) -> usize {
        self.markdown_max_chars.max(1)
    }

    /// Overlap kept strictly below the chunk size so chunking always advances.
    pub fn markdown_overlap_chars(&self) -> usize {
        self.markdown_overlap_chars
            .min(self.markdown_max_chars().saturating_sub(1))
    }

    pub fn code_max_chars(&self) -> usize {
        self.code_max_chars.max(1)
    }

    pub fn max_file_bytes(&self) -> u64 {
        self.max_file_bytes.max(1)
    }

    pub fn stale_after_days(&self) -> i64 {
        self.stale_after_days.clamp(1, (SETTINGS_MAX_SECONDS / SECONDS_PER_DAY) as i64)
    }

    pub fn mmr_lambda(&self) -> f64 {
        ratio(self.mmr_lambda)
    }

    pub fn dedup_similarity(&self) -> f64 {
        ratio(self.dedup_similarity)
    }

    pub fn busy_timeout(&self) -> Duration {
        Duration::from_millis(millis(i64::try_from(self.busy_timeout_ms).unwrap_or(i64::MAX)) as u64)
    }

    pub fn vector_cache_max_bytes(&self) -> usize {
        self.vector_cache_max_bytes.max(1)
    }

    pub fn vector_cache_max_matrices(&self) -> usize {
        self.vector_cache_max_matrices.max(1)
    }

    pub fn vector_cache_idle(&self) -> Duration {
        Duration::from_secs(minutes(self.vector_cache_idle_minutes) * SECONDS_PER_MINUTE)
    }

    pub fn hook_max_chars(&self) -> usize {
        self.hook_max_chars.max(1)
    }

    pub fn hook_k(&self) -> usize {
        self.hook_k.max(1)
    }
}

impl Default for MemorySettings {
    fn default() -> Self {
        MemorySettings {
            markdown_max_chars: DEFAULT_MARKDOWN_MAX_CHARS,
            markdown_overlap_chars: DEFAULT_MARKDOWN_OVERLAP_CHARS,
            code_max_chars: DEFAULT_CODE_MAX_CHARS,
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            stale_after_days: DEFAULT_STALE_AFTER_DAYS,
            mmr_lambda: DEFAULT_MMR_LAMBDA,
            dedup_similarity: DEFAULT_DEDUP_SIMILARITY,
            busy_timeout_ms: DEFAULT_BUSY_TIMEOUT_MS,
            vector_cache_max_bytes: DEFAULT_VECTOR_CACHE_MAX_BYTES,
            vector_cache_max_matrices: DEFAULT_VECTOR_CACHE_MAX_MATRICES,
            vector_cache_idle_minutes: DEFAULT_VECTOR_CACHE_IDLE_MINUTES,
            hook_max_chars: DEFAULT_HOOK_MAX_CHARS,
            hook_k: DEFAULT_HOOK_K,
            source_weights: SourceWeights::default(),
        }
    }
}
