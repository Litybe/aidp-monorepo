//! The text of each run the doctor classified, kept with the row revision it was read at, so the
//! run's stage folders are listed once per change of the run and not once per pass.

use std::collections::BTreeMap;
use std::sync::Mutex;

/// Runs kept; the cache is dropped when it grows past this.
const RUN_TEXT_CACHE_LIMIT: usize = 256;

#[derive(Default)]
pub struct RunTextCache {
    entries: Mutex<BTreeMap<String, (i64, String)>>,
}

impl RunTextCache {
    /// The cached text of `run_id` when it was read at `revision`, else `read()`, remembered.
    pub fn get_or_read(
        &self,
        run_id: &str,
        revision: i64,
        read: impl FnOnce() -> String,
    ) -> String {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((cached, text)) = entries.get(run_id) {
            if *cached == revision {
                return text.clone();
            }
        }
        let text = read();
        if entries.len() >= RUN_TEXT_CACHE_LIMIT {
            entries.clear();
        }
        entries.insert(run_id.to_string(), (revision, text.clone()));
        text
    }
}

#[cfg(test)]
#[path = "../../tests/unit/doctor_run_text_cache_tests.rs"]
mod tests;
