//! Defaults of the `memory:` section of `config.yaml`.

pub const DEFAULT_MARKDOWN_MAX_CHARS: usize = 1200;
pub const DEFAULT_MARKDOWN_OVERLAP_CHARS: usize = 150;
pub const DEFAULT_CODE_MAX_CHARS: usize = 1800;
pub const DEFAULT_MAX_FILE_BYTES: u64 = 1_000_000;
pub const DEFAULT_STALE_AFTER_DAYS: i64 = 60;
pub const DEFAULT_MMR_LAMBDA: f64 = 0.7;
pub const DEFAULT_DEDUP_SIMILARITY: f64 = 0.55;
pub const DEFAULT_BUSY_TIMEOUT_MS: u64 = 5000;
pub const DEFAULT_VECTOR_CACHE_MAX_BYTES: usize = 256 * 1024 * 1024;
pub const DEFAULT_VECTOR_CACHE_MAX_MATRICES: usize = 4;
pub const DEFAULT_VECTOR_CACHE_IDLE_MINUTES: u64 = 10;
pub const DEFAULT_HOOK_MAX_CHARS: usize = 9000;
pub const DEFAULT_HOOK_K: usize = 12;
pub const DEFAULT_WEIGHT_MEMORY: f64 = 1.5;
pub const DEFAULT_WEIGHT_BIBLE: f64 = 1.2;
pub const DEFAULT_WEIGHT_DOC: f64 = 1.0;
pub const DEFAULT_WEIGHT_CODE: f64 = 1.0;
pub const DEFAULT_WEIGHT_KNOWLEDGE: f64 = 0.9;
pub const DEFAULT_WEIGHT_TICKET: f64 = 0.7;
