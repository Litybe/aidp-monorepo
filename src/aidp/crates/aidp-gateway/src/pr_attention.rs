//! Fingerprint store of pull request attention events, persisted in `pr-attention.json`.

use crate::json_store::JsonStore;
use crate::models::attention_read_request::AttentionReadRequest;
use crate::models::attention_signal::AttentionSignal;
use crate::models::pr_attention_file::PrAttentionFile;
use crate::models::pr_attention_record::PrAttentionRecord;
use crate::store::{document_error_of, UnreadableDocument};
use aidp_integrations::squad::lane::mark_key;
use std::path::Path;

pub const ATTENTION_FILE: &str = "pr-attention.json";

/// Records keyed by fingerprint; writes are serialized and atomic.
pub struct PrAttention {
    store: JsonStore<PrAttentionFile>,
}

/// The unreadable-document report of `pr-attention.json` under `state_dir`, when it is one.
pub fn document_error(state_dir: &Path) -> Option<UnreadableDocument> {
    document_error_of::<PrAttentionFile>(state_dir, ATTENTION_FILE)
}

impl PrAttention {
    /// Applies `change`; a refused or failed write is logged and answers the empty value, so signals
    /// that could not be recorded are not announced again at every poll.
    fn update<R: Default>(&self, change: impl FnOnce(&mut PrAttentionFile) -> R) -> R {
        self.store.update(change).unwrap_or_else(|error| {
            tracing::warn!(error = %error, "pr attention write failed");
            R::default()
        })
    }

    pub fn new(state_dir: &Path) -> Self {
        PrAttention {
            store: JsonStore::new(state_dir.join(ATTENTION_FILE)),
        }
    }

    /// Stores signals never seen before and returns only those new records.
    pub fn upsert_new(
        &self,
        signals: &[AttentionSignal],
        repo: &str,
        number: u64,
        head_sha: &str,
        now: &str,
    ) -> Vec<PrAttentionRecord> {
        self.update(|stored| {
            stored.evaluated.insert(mark_key(repo, number));
            let mut created = Vec::new();
            for signal in signals {
                if stored.records.contains_key(&signal.fingerprint) {
                    continue;
                }
                let record = PrAttentionRecord {
                    fingerprint: signal.fingerprint.clone(),
                    repo: repo.to_string(),
                    number,
                    signal: signal.kind,
                    head_sha: head_sha.to_string(),
                    detail: signal.detail.clone(),
                    first_seen: now.to_string(),
                    notified: signal.notify,
                    read: false,
                };
                stored
                    .records
                    .insert(record.fingerprint.clone(), record.clone());
                created.push(record);
            }
            created
        })
    }

    /// Whether signals of this pull request were already computed once.
    pub fn was_evaluated(&self, repo: &str, number: u64) -> bool {
        let stored = self.store.read();
        stored.evaluated.contains(&mark_key(repo, number))
            || stored
                .records
                .values()
                .any(|record| record.repo == repo && record.number == number)
    }

    /// Records newest first, optionally only the unread ones.
    pub fn list(&self, unread_only: bool) -> Vec<PrAttentionRecord> {
        let mut records: Vec<PrAttentionRecord> = self
            .store
            .read()
            .records
            .into_values()
            .filter(|record| !unread_only || !record.read)
            .collect();
        records.sort_by(|left, right| right.first_seen.cmp(&left.first_seen));
        records
    }

    /// Marks records read and returns how many changed.
    pub fn mark_read(&self, request: &AttentionReadRequest) -> usize {
        let everything = request.all.unwrap_or(false);
        let wanted = request.fingerprints.as_deref().unwrap_or(&[]);
        self.update(|stored| {
            let mut changed = 0;
            for record in stored.records.values_mut() {
                let selected = everything || wanted.contains(&record.fingerprint);
                if selected && !record.read {
                    record.read = true;
                    changed += 1;
                }
            }
            changed
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/pr_attention_tests.rs"]
mod pr_attention_tests;

#[cfg(test)]
#[path = "../tests/unit/pr_attention_routes_tests.rs"]
mod pr_attention_routes_tests;
