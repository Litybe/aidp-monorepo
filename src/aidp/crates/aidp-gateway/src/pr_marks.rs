//! Local per-machine marks on pull requests, persisted in `pr-marks.json`.

use aidp_gateway_base::json_store::JsonStore;
use aidp_gateway_base::store::{document_error_of, UnreadableDocument};
use aidp_integrations::models::pr_mark::PrMark;
use std::collections::BTreeMap;
use std::path::Path;

pub const MARKS_FILE: &str = "pr-marks.json";

/// Marks keyed by `owner/repo#number`; writes are serialized and atomic.
pub struct PrMarks {
    store: JsonStore<BTreeMap<String, PrMark>>,
}

/// The unreadable-document report of `pr-marks.json` under `state_dir`, when it is one.
pub fn document_error(state_dir: &Path) -> Option<UnreadableDocument> {
    document_error_of::<BTreeMap<String, PrMark>>(state_dir, MARKS_FILE)
}

impl PrMarks {
    pub fn new(state_dir: &Path) -> Self {
        PrMarks {
            store: JsonStore::new(state_dir.join(MARKS_FILE)),
        }
    }

    /// Every stored mark; a missing or corrupt file is an empty map.
    pub fn all(&self) -> BTreeMap<String, PrMark> {
        self.store.read()
    }

    /// Applies `change` to the mark of `key`, creating it when absent, and saves the file.
    pub fn update(&self, key: &str, change: impl FnOnce(&mut PrMark)) -> anyhow::Result<PrMark> {
        self.store.update(|marks| {
            let mark = marks.entry(key.to_string()).or_default();
            change(mark);
            mark.clone()
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/pr_marks_tests.rs"]
mod tests;
