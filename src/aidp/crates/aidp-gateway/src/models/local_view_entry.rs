use std::path::PathBuf;
use std::time::Instant;

/// A directory a view token serves, with the instant and the sequence number of its last use.
pub struct LocalViewEntry {
    pub directory: PathBuf,
    pub last_used: Instant,
    pub sequence: u64,
}
