use std::path::PathBuf;
use std::time::Instant;

/// A directory a view token serves, with the instant it was last used.
pub struct LocalViewEntry {
    pub directory: PathBuf,
    pub last_used: Instant,
}
