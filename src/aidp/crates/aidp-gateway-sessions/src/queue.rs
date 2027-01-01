//! Launch queue: at most one session runs per workspace, extra launches wait here as `queued`
//! sessions. `SessionManager` launches them once the running session ends.

use crate::bus::Bus;
use crate::models::constants::bus_events::SESSION_DEQUEUED_EVENT;
use crate::models::enums::dequeue_reason::DequeueReason;
use crate::models::enums::queue_reason::QueueReason;
use crate::models::lane_request::LaneRequest;
pub use crate::models::queued_launch::QueuedLaunch;
use crate::models::session_dequeued::SessionDequeued;
use crate::sessions::SessionRecord;
use crate::store::{document_error_of, UnreadableDocument};
use aidp_util::sync::lock;
use serde_json::json;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The legacy JSON document the queue used to live in.
pub const QUEUE_FILE: &str = "queue.json";
const SESSION_QUEUED_EVENT: &str = "session.queued";

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Admission {
    Start,
    Queue,
}

/// One running session per workspace; `running_keys` lists the live sessions' workspace keys.
pub fn admit(workspace_key: &str, running_keys: &[String]) -> Admission {
    if running_keys.iter().any(|key| key == workspace_key) {
        Admission::Queue
    } else {
        Admission::Start
    }
}

/// A live writer: its workspace key and the shared-writer group it joined, if any.
pub type WriterLane = (String, Option<String>);

/// True when every live writer on `workspace_key` carries `group`, a non-empty group.
fn shares_writer_group(workspace_key: &str, group: Option<&str>, writers: &[WriterLane]) -> bool {
    let Some(group) = group.filter(|name| !name.is_empty()) else {
        return false;
    };
    writers
        .iter()
        .filter(|(key, _)| key == workspace_key)
        .all(|(_, writer_group)| writer_group.as_deref() == Some(group))
}

/// Admission for a session that may be read-only (permission mode `plan`).
/// Writers need a free workspace key unless every live writer there shares their group.
pub fn admit_lane(
    request: LaneRequest<'_>,
    writers: &[WriterLane],
    read_only_keys: &[String],
    read_only_ceiling: usize,
) -> Admission {
    let LaneRequest {
        workspace_key,
        read_only,
        shared_writer_group,
    } = request;
    if !read_only {
        let writer_keys: Vec<String> = writers.iter().map(|(key, _)| key.clone()).collect();
        if admit(workspace_key, &writer_keys) == Admission::Start
            || shares_writer_group(workspace_key, shared_writer_group, writers)
        {
            return Admission::Start;
        }
        return Admission::Queue;
    }
    let live = read_only_keys
        .iter()
        .filter(|key| key.as_str() == workspace_key)
        .count();
    if live < read_only_ceiling {
        Admission::Start
    } else {
        Admission::Queue
    }
}

/// Global gate: no new session starts while `live` sessions already run `ceiling` of them.
pub fn admit_global(live: usize, ceiling: usize) -> Admission {
    if live >= ceiling {
        Admission::Queue
    } else {
        Admission::Start
    }
}

/// The wire reason recorded on a queued launch.
pub fn queue_reason(read_only: bool) -> QueueReason {
    if read_only {
        QueueReason::ReadOnlyCeiling
    } else {
        QueueReason::WorkspaceBusy
    }
}

fn queued_instant(entry: &QueuedLaunch) -> i64 {
    aidp_util::time::millis_of(&entry.queued_at).unwrap_or(i64::MAX)
}

pub struct Queue {
    database: Arc<aidp_state::StateDb>,
    list: Mutex<Vec<QueuedLaunch>>,
    bus: Arc<Bus>,
}

/// The unreadable-document report of the legacy `queue.json` under `state_dir`, when it is one.
pub fn document_error(state_dir: &Path) -> Option<UnreadableDocument> {
    document_error_of::<Vec<QueuedLaunch>>(state_dir, QUEUE_FILE)
}

impl Queue {
    /// The queue stored in the `session_queue` table of `database`.
    pub fn load(database: Arc<aidp_state::StateDb>, bus: Arc<Bus>) -> Self {
        let list = crate::session_db::queued_launches(&database).unwrap_or_else(|error| {
            tracing::error!(%error, "queue not loaded");
            Vec::new()
        });
        Queue {
            database,
            list: Mutex::new(list),
            bus,
        }
    }

    /// Dispatch order: `priority` descending, then the `queuedAt` instant ascending.
    fn sorted(mut list: Vec<QueuedLaunch>) -> Vec<QueuedLaunch> {
        list.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| queued_instant(a).cmp(&queued_instant(b)))
        });
        list
    }

    pub fn list(&self, project_id: Option<&str>) -> Vec<QueuedLaunch> {
        let filtered: Vec<QueuedLaunch> = {
            let l = lock(&self.list);
            match project_id {
                Some(pid) => l.iter().filter(|e| e.project_id == pid).cloned().collect(),
                None => l.clone(),
            }
        };
        Self::sorted(filtered)
    }

    pub fn depth(&self) -> usize {
        lock(&self.list).len()
    }

    pub fn get(&self, id: &str) -> Option<QueuedLaunch> {
        lock(&self.list).iter().find(|e| e.id == id).cloned()
    }

    /// Stores the queued session `record` with its replay row in one write, then lists `entry`.
    pub fn enqueue(
        &self,
        entry: QueuedLaunch,
        record: &SessionRecord,
    ) -> anyhow::Result<QueuedLaunch> {
        crate::session_db::save_queued(&self.database, record, &entry)?;
        lock(&self.list).push(entry.clone());
        self.bus.emit(SESSION_QUEUED_EVENT, entry.public());
        Ok(entry)
    }

    /// Lists again a claimed entry whose launch went back to waiting; its rows never left the database.
    pub fn requeue(&self, entry: QueuedLaunch) {
        lock(&self.list).push(entry);
    }

    /// Sets priority to `1 + max` of its project's entries, making it next out.
    pub fn promote(&self, id: &str) -> Option<QueuedLaunch> {
        let mut l = lock(&self.list);
        let project_id = l.iter().find(|e| e.id == id)?.project_id.clone();
        let max_priority = l
            .iter()
            .filter(|e| e.project_id == project_id)
            .map(|e| e.priority)
            .max()
            .unwrap_or(0);
        let entry = l.iter_mut().find(|e| e.id == id)?;
        entry.priority = max_priority + 1;
        let updated = entry.clone();
        if let Err(error) =
            crate::session_db::set_queue_priority(&self.database, id, updated.priority)
        {
            tracing::warn!(%error, "cannot save queue priority");
        }
        Some(updated)
    }

    /// Deletes the never-started session of entry `id` with its rows in one write, then unlists it;
    /// a failed delete leaves the entry listed and returns the error.
    pub fn cancel(&self, id: &str) -> anyhow::Result<Option<QueuedLaunch>> {
        let Some(removed) = self.get(id) else {
            return Ok(None);
        };
        crate::session_db::delete(&self.database, id)?;
        lock(&self.list).retain(|entry| entry.id != id);
        self.bus.emit(
            SESSION_DEQUEUED_EVENT,
            json!(SessionDequeued::new(
                &removed.id,
                &removed.project_id,
                DequeueReason::Cancelled
            )),
        );
        Ok(Some(removed))
    }

    /// Unlists and returns the entry with queue id `id`. Emits nothing; its rows go with the
    /// session's next transition.
    pub fn take(&self, id: &str) -> Option<QueuedLaunch> {
        let mut l = lock(&self.list);
        let pos = l.iter().position(|e| e.id == id)?;
        Some(l.remove(pos))
    }

    /// Unlists and returns the first entry waiting on `workspace_key`, in dispatch order.
    /// Emits nothing; the caller emits `session.dequeued`.
    pub fn take_next(&self, workspace_key: &str) -> Option<QueuedLaunch> {
        let mut l = lock(&self.list);
        let sorted = Self::sorted(l.clone());
        let next = sorted
            .into_iter()
            .find(|e| e.admission_key() == workspace_key)?;
        let pos = l.iter().position(|e| e.id == next.id)?;
        Some(l.remove(pos))
    }
}

#[cfg(test)]
#[path = "../tests/unit/queue_tests.rs"]
mod tests;
