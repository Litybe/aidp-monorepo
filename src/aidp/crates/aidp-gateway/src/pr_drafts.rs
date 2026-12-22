//! Local review drafts per pull request, persisted in `pr-drafts.json`.

use crate::json_store::JsonStore;
use crate::models::pr_drafts_file::PrDraftsFile;
use crate::store::{document_error_of, UnreadableDocument};
use aidp_integrations::models::review_draft::ReviewDraft;
use std::path::Path;

pub const DRAFTS_FILE: &str = "pr-drafts.json";

/// Draft store; writes are serialized and atomic, so drafts survive a restart.
pub struct PrDrafts {
    store: JsonStore<PrDraftsFile>,
}

/// Key of a pull request in the stores: `owner/repo#number`.
pub fn draft_key(repo: &str, number: u64) -> String {
    format!("{repo}#{number}")
}

/// The unreadable-document report of `pr-drafts.json` under `state_dir`, when it is one.
pub fn document_error(state_dir: &Path) -> Option<UnreadableDocument> {
    document_error_of::<PrDraftsFile>(state_dir, DRAFTS_FILE)
}

impl PrDrafts {
    pub fn new(state_dir: &Path) -> Self {
        PrDrafts {
            store: JsonStore::new(state_dir.join(DRAFTS_FILE)),
        }
    }

    /// Drafts of one pull request; empty when none are stored.
    pub fn get(&self, repo: &str, number: u64) -> Vec<ReviewDraft> {
        self.store
            .read()
            .0
            .remove(&draft_key(repo, number))
            .unwrap_or_default()
    }

    /// Replaces every draft of the pull request; an empty list removes the entry.
    pub fn put(&self, repo: &str, number: u64, drafts: Vec<ReviewDraft>) -> anyhow::Result<()> {
        let key = draft_key(repo, number);
        self.store.update(|stored| {
            if drafts.is_empty() {
                stored.0.remove(&key);
            } else {
                stored.0.insert(key, drafts);
            }
        })
    }

    /// Drops the drafts of the pull request; call it only after a successful submit.
    pub fn clear(&self, repo: &str, number: u64) -> anyhow::Result<()> {
        self.put(repo, number, Vec::new())
    }
}

#[cfg(test)]
#[path = "tests/units/pr_drafts_tests.rs"]
mod pr_drafts_tests;
