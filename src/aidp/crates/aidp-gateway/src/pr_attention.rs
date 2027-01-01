//! Fingerprint store of pull request attention events, persisted in `pr-attention.json`.

use crate::models::attention_read_request::AttentionReadRequest;
use crate::models::pr_attention_file::PrAttentionFile;
use crate::models::pr_attention_record::PrAttentionRecord;
use crate::models::pr_signals::PrSignals;
use aidp_gateway_base::json_store::JsonStore;
use aidp_gateway_base::store::{document_error_of, UnreadableDocument};
use aidp_integrations::models::squad_prs::SquadPrs;
use aidp_integrations::squad::lane::pr_key;
use aidp_util::sync::lock;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

pub const ATTENTION_FILE: &str = "pr-attention.json";

/// Records keyed by fingerprint; writes are serialized and atomic.
pub struct PrAttention {
    store: JsonStore<PrAttentionFile>,
    pub(crate) passes: CoalescedPass,
}

/// One attention pass at a time: requests made while it runs share one further pass.
#[derive(Default)]
pub(crate) struct CoalescedPass(Mutex<PassState>);

#[derive(Default)]
struct PassState {
    running: bool,
    again: bool,
}

impl CoalescedPass {
    /// True when the caller has to [`CoalescedPass::run`] the pass.
    pub(crate) fn request(&self) -> bool {
        let mut state = lock(&self.0);
        state.again = state.running;
        !std::mem::replace(&mut state.running, true)
    }

    pub(crate) fn run(&self, mut pass: impl FnMut()) {
        let _reset = ResetOnPanic(self);
        loop {
            pass();
            let mut state = lock(&self.0);
            if !std::mem::take(&mut state.again) {
                state.running = false;
                return;
            }
        }
    }
}

struct ResetOnPanic<'a>(&'a CoalescedPass);

impl Drop for ResetOnPanic<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            *lock(&self.0 .0) = PassState::default();
        }
    }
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
            passes: CoalescedPass::default(),
        }
    }

    /// Stores the unknown signals of a whole batch in one write, drops what closed PRs left behind,
    /// and returns the new records to announce: a PR evaluated first while unseen is stored as read.
    pub fn record(
        &self,
        data: &SquadPrs,
        pulls: &[PrSignals],
        now: &str,
    ) -> Vec<PrAttentionRecord> {
        self.update(|stored| {
            let mut announced = Vec::new();
            for pull in pulls {
                let baseline = pull.unseen && !was_evaluated(stored, &pull.repo, pull.number);
                stored.evaluated.insert(pr_key(&pull.repo, pull.number));
                for signal in &pull.signals {
                    if stored.records.contains_key(&signal.fingerprint) {
                        continue;
                    }
                    let record = PrAttentionRecord {
                        fingerprint: signal.fingerprint.clone(),
                        repo: pull.repo.clone(),
                        number: pull.number,
                        signal: signal.kind,
                        head_sha: pull.head_sha.clone(),
                        detail: signal.detail.clone(),
                        first_seen: now.to_string(),
                        notified: signal.notify,
                        read: baseline,
                    };
                    stored
                        .records
                        .insert(record.fingerprint.clone(), record.clone());
                    if !baseline {
                        announced.push(record);
                    }
                }
            }
            purge_closed(stored, data);
            announced
        })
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

fn was_evaluated(stored: &PrAttentionFile, repo: &str, number: u64) -> bool {
    stored.evaluated.contains(&pr_key(repo, number))
        || stored
            .records
            .values()
            .any(|record| record.repo == repo && record.number == number)
}

/// Closed means absent from a repository that was listed whole.
fn is_closed(data: &SquadPrs, repo: &str, number: u64) -> bool {
    data.repos.iter().any(|listed| listed == repo)
        && !data
            .degraded
            .iter()
            .any(|part| part.repos.is_empty() || part.repos.iter().any(|failed| failed == repo))
        && !data
            .prs
            .iter()
            .any(|pr| pr.repo == repo && pr.number == number)
}

/// Drops the read records of closed PRs; unread ones stay in the inbox until they are read.
fn purge_closed(stored: &mut PrAttentionFile, data: &SquadPrs) {
    stored
        .records
        .retain(|_, record| !record.read || !is_closed(data, &record.repo, record.number));
    let recorded: BTreeSet<String> = stored
        .records
        .values()
        .map(|record| pr_key(&record.repo, record.number))
        .collect();
    stored.evaluated.retain(|key| {
        recorded.contains(key)
            || !key.rsplit_once('#').is_some_and(|(repo, number)| {
                number
                    .parse()
                    .is_ok_and(|number| is_closed(data, repo, number))
            })
    });
}

#[cfg(test)]
#[path = "../tests/unit/pr_attention_tests.rs"]
mod pr_attention_tests;

#[cfg(test)]
#[path = "../tests/unit/pr_attention_routes_tests.rs"]
mod pr_attention_routes_tests;
