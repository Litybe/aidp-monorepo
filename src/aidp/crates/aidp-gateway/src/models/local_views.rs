use crate::models::constants::local_view::{MAX_TOKENS, TOKEN_TTL};
use crate::models::local_view_entry::LocalViewEntry;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

/// In-memory table of view tokens, bounded in size and idle time.
#[derive(Default)]
pub struct LocalViews {
    entries: Mutex<HashMap<String, LocalViewEntry>>,
}

impl LocalViews {
    /// Registers `directory` under a fresh random token; `None` when the table is full.
    pub fn register(&self, directory: PathBuf) -> Option<String> {
        let token = crate::ids::new_id().replace('-', "");
        let mut entries = crate::sync::lock(&self.entries);
        entries.retain(|_, entry| entry.last_used.elapsed() <= TOKEN_TTL);
        if entries.len() >= MAX_TOKENS {
            return None;
        }
        entries.insert(
            token.clone(),
            LocalViewEntry {
                directory,
                last_used: Instant::now(),
            },
        );
        Some(token)
    }

    /// The directory of a live token, which stays alive for another [`TOKEN_TTL`].
    pub fn directory(&self, token: &str) -> Option<PathBuf> {
        let mut entries = crate::sync::lock(&self.entries);
        entries.retain(|_, entry| entry.last_used.elapsed() <= TOKEN_TTL);
        let entry = entries.get_mut(token)?;
        entry.last_used = Instant::now();
        Some(entry.directory.clone())
    }
}
