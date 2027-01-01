//! Fix sessions whose end is still to be handled, persisted in `pr-fix-tracking.json`.

use crate::models::fix_tracking::FixTracking;
use aidp_gateway_base::json_store::JsonStore;
use aidp_gateway_base::store::{document_error_of, UnreadableDocument};
use std::collections::BTreeMap;
use std::path::Path;
use tracing::warn;

pub const FIX_TRACKING_FILE: &str = "pr-fix-tracking.json";

/// Trackings keyed by session id; writes are serialized and atomic.
pub struct PrFixTrackings {
    store: JsonStore<BTreeMap<String, FixTracking>>,
}

/// The unreadable-document report of `pr-fix-tracking.json` under `state_dir`, when it is one.
pub fn document_error(state_dir: &Path) -> Option<UnreadableDocument> {
    document_error_of::<BTreeMap<String, FixTracking>>(state_dir, FIX_TRACKING_FILE)
}

impl PrFixTrackings {
    pub fn new(state_dir: &Path) -> Self {
        PrFixTrackings {
            store: JsonStore::new(state_dir.join(FIX_TRACKING_FILE)),
        }
    }

    pub fn all(&self) -> Vec<FixTracking> {
        self.store.read().into_values().collect()
    }

    /// Stores `tracking`; failures are logged only.
    pub fn add(&self, tracking: &FixTracking) {
        let added = self.store.update(|all| {
            all.insert(tracking.session_id.clone(), tracking.clone());
        });
        if let Err(error) = added {
            warn!("pr fix tracking not written: {error}");
        }
    }

    /// Forgets the tracking of `session_id`; failures are logged only.
    pub fn remove(&self, session_id: &str) {
        let removed = self.store.update(|all| {
            all.remove(session_id);
        });
        if let Err(error) = removed {
            warn!("pr fix tracking not removed: {error}");
        }
    }
}
