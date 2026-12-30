use crate::models::constants::settings_limits::SECONDS_PER_MINUTE;
use crate::models::constants::settings_memory::{
    DEFAULT_BUSY_TIMEOUT_MS, DEFAULT_CODE_MAX_CHARS, DEFAULT_DEDUP_SIMILARITY, DEFAULT_HOOK_K,
    DEFAULT_HOOK_MAX_CHARS, DEFAULT_MARKDOWN_MAX_CHARS, DEFAULT_MARKDOWN_OVERLAP_CHARS,
    DEFAULT_MAX_FILE_BYTES, DEFAULT_MMR_LAMBDA, DEFAULT_STALE_AFTER_DAYS,
    DEFAULT_VECTOR_CACHE_IDLE_MINUTES, DEFAULT_VECTOR_CACHE_MAX_BYTES,
    DEFAULT_VECTOR_CACHE_MAX_MATRICES,
};
use crate::models::source_weights::SourceWeights;
use crate::settings::{
    ratio, BOUND_BUSY_MILLIS, BOUND_CACHE_BYTES, BOUND_CHARS, BOUND_COUNT, BOUND_DAYS,
    BOUND_FILE_BYTES, BOUND_KEEP_MINUTES, BOUND_SIZE_OR_ZERO,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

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
        BOUND_CHARS.clamp_usize(self.markdown_max_chars)
    }

    /// Overlap kept strictly below the chunk size so chunking always advances.
    pub fn markdown_overlap_chars(&self) -> usize {
        BOUND_SIZE_OR_ZERO
            .clamp_usize(self.markdown_overlap_chars)
            .min(self.markdown_max_chars().saturating_sub(1))
    }

    pub fn code_max_chars(&self) -> usize {
        BOUND_CHARS.clamp_usize(self.code_max_chars)
    }

    pub fn max_file_bytes(&self) -> u64 {
        BOUND_FILE_BYTES.clamp(self.max_file_bytes)
    }

    pub fn stale_after_days(&self) -> i64 {
        BOUND_DAYS.clamp_i64(self.stale_after_days)
    }

    pub fn mmr_lambda(&self) -> f64 {
        ratio(self.mmr_lambda)
    }

    pub fn dedup_similarity(&self) -> f64 {
        ratio(self.dedup_similarity)
    }

    pub fn busy_timeout(&self) -> Duration {
        Duration::from_millis(BOUND_BUSY_MILLIS.clamp(self.busy_timeout_ms))
    }

    pub fn vector_cache_max_bytes(&self) -> usize {
        BOUND_CACHE_BYTES.clamp_usize(self.vector_cache_max_bytes)
    }

    pub fn vector_cache_max_matrices(&self) -> usize {
        BOUND_COUNT.clamp_usize(self.vector_cache_max_matrices)
    }

    /// Zero keeps the matrices loaded.
    pub fn vector_cache_idle(&self) -> Duration {
        Duration::from_secs(
            BOUND_KEEP_MINUTES
                .clamp(self.vector_cache_idle_minutes)
                .saturating_mul(SECONDS_PER_MINUTE),
        )
    }

    pub fn hook_max_chars(&self) -> usize {
        BOUND_CHARS.clamp_usize(self.hook_max_chars)
    }

    /// The weights bounded to their range; read these, not the field.
    pub fn source_weights(&self) -> SourceWeights {
        self.source_weights.clamped()
    }

    pub fn hook_k(&self) -> usize {
        BOUND_COUNT.clamp_usize(self.hook_k)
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
