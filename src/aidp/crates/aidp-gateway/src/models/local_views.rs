use crate::models::constants::local_view::{MAX_TOKENS, TOKEN_TTL};
use crate::models::local_view_entry::LocalViewEntry;
use aidp_util::sync::lock;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// In-memory table of view tokens, bounded in size and idle time.
#[derive(Default)]
pub struct LocalViews {
    entries: Mutex<HashMap<String, LocalViewEntry>>,
    sequence: AtomicU64,
}

impl LocalViews {
    /// Token of `directory`: the live one when it has one, else a fresh random one. A full table evicts its least recently used entry.
    pub fn register(&self, directory: PathBuf) -> String {
        let mut entries = lock(&self.entries);
        entries.retain(|_, entry| entry.last_used.elapsed() <= TOKEN_TTL);
        if let Some((token, entry)) = entries
            .iter_mut()
            .find(|(_, entry)| entry.directory == directory)
        {
            entry.last_used = Instant::now();
            entry.sequence = self.sequence.fetch_add(1, Ordering::Relaxed);
            return token.clone();
        }
        if entries.len() >= MAX_TOKENS {
            let oldest = entries
                .iter()
                .min_by_key(|(_, entry)| entry.sequence)
                .map(|(token, _)| token.clone());
            if let Some(oldest) = oldest {
                entries.remove(&oldest);
            }
        }
        let token = crate::ids::new_id().replace('-', "");
        entries.insert(
            token.clone(),
            LocalViewEntry {
                directory,
                last_used: Instant::now(),
                sequence: self.sequence.fetch_add(1, Ordering::Relaxed),
            },
        );
        token
    }

    /// The directory of a live token, which stays alive for another [`TOKEN_TTL`].
    pub fn directory(&self, token: &str) -> Option<PathBuf> {
        let mut entries = lock(&self.entries);
        entries.retain(|_, entry| entry.last_used.elapsed() <= TOKEN_TTL);
        let entry = entries.get_mut(token)?;
        entry.last_used = Instant::now();
        entry.sequence = self.sequence.fetch_add(1, Ordering::Relaxed);
        Some(entry.directory.clone())
    }
}
