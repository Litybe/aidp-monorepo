/// Pragma selecting the journal mode.
pub const PRAGMA_JOURNAL_MODE: &str = "journal_mode";
/// Journal mode of a file database: readers never block the writer.
pub const JOURNAL_MODE_WAL: &str = "WAL";
/// Pragma selecting the sync level.
pub const PRAGMA_SYNCHRONOUS: &str = "synchronous";
/// Sync level safe under WAL, without an fsync per commit.
pub const SYNCHRONOUS_NORMAL: &str = "NORMAL";
/// Sync level of a throwaway test database: no fsync at all.
pub const SYNCHRONOUS_OFF: &str = "OFF";
/// Pragma enforcing foreign keys.
pub const PRAGMA_FOREIGN_KEYS: &str = "foreign_keys";
/// Pragma capping the page cache.
pub const PRAGMA_CACHE_SIZE: &str = "cache_size";
/// Page cache cap: a negative value is in KiB, so 32 MB.
pub const CACHE_SIZE_KIB_NEGATIVE: i64 = -32000;
/// Pragma sizing the memory map.
pub const PRAGMA_MMAP_SIZE: &str = "mmap_size";
/// No memory-mapped I/O: the page cache is the only cache.
pub const MMAP_SIZE_BYTES: i64 = 0;
/// Pragma bounding the `-wal` file left after a checkpoint.
pub const PRAGMA_JOURNAL_SIZE_LIMIT: &str = "journal_size_limit";
/// Largest `-wal` file kept after a checkpoint, in bytes (16 MB).
pub const JOURNAL_SIZE_LIMIT_BYTES: i64 = 16 * 1024 * 1024;
/// How long a statement waits on a lock held by another connection or process.
pub const BUSY_TIMEOUT_MS: u64 = 5000;
/// How long a handle being dropped waits for another connection before leaving the log in place.
pub const DROP_CHECKPOINT_WAIT_MS: u64 = 250;
/// Statement that folds the `-wal` file into the database and truncates it to zero bytes.
pub const WAL_CHECKPOINT_TRUNCATE: &str = "PRAGMA wal_checkpoint(TRUNCATE)";
/// Pause between two attempts to switch a freshly created file to WAL.
pub const WAL_RETRY_SLEEP_MS: u64 = 10;
/// Statement that refreshes the query planner statistics before a connection closes.
pub const PRAGMA_OPTIMIZE: &str = "PRAGMA optimize";
/// Statements that rebuild the file, then refresh the planner statistics and the optimizer data.
pub const COMPACT_STATEMENTS: &str = "VACUUM; ANALYZE; PRAGMA optimize";
/// Pragma preventing writes on pooled read-only connections.
pub const PRAGMA_QUERY_ONLY: &str = "query_only";
/// Maximum idle read-only connections kept per file-backed handle.
pub const READER_POOL_MAX: usize = 4;
