//! The queue side of the session manager: admission replay, promotion, cancel and restart requeue.

use super::*;
use crate::models::enums::session_error::SessionError;
use crate::models::launch_not_withdrawn::LaunchNotWithdrawn;
use crate::models::queued_lane::QueuedLane;
use crate::models::session_dequeued::SessionDequeued;
use aidp_gateway_base::models::launch::Launch;
use aidp_gateway_base::models::start_request::StartRequest;
use aidp_util::carried_error::CarriedError;
use serde::Deserialize;

impl SessionManager {
    /// Launches the queued sessions the previous stop left to resume; a no-op when there is none.
    pub fn drain_resumed(self: &Arc<Self>) {
        let waiting = self.queue.list(None).into_iter().any(|entry| {
            self.snapshot(&entry.id)
                .is_some_and(|record| record.resumed)
        });
        if waiting {
            self.drain_queue();
        }
    }

    /// Moves the live session `id` to `queued` with its replay row so the next start relaunches it.
    /// False, changing nothing, unless the shutdown killed its agent (`killed`) and it is eligible.
    pub(super) fn requeue_for_restart(&self, id: &str, killed: bool) -> bool {
        let providers = lock(&self.providers).clone();
        let requeued = self.with_id_lock(id, || {
            let Some(orig) = lock(&self.index).get(id).cloned() else {
                return false;
            };
            let mut rec = SessionRecord::clone(&orig);
            if rec.resumed && rec.status == SessionStatus::Queued {
                return true;
            }
            if !killed {
                return false;
            }
            let Some(request) = crate::session_resume::relaunch_request(
                &self.database,
                &providers,
                &self.projects,
                &rec,
            ) else {
                return false;
            };
            let previous = rec.status;
            let event = SessionEvent::DaemonRestarted { resumable: true };
            if apply_machine(&mut rec, event).is_err() {
                return false;
            }
            rec.pending_question = None;
            let queued = crate::session_resume::queued_launch(&rec, request);
            if let Err(error) =
                crate::session_db::save_requeued(&self.database, &rec, previous, event, &queued)
            {
                error!(target: SESSIONS_LOG_TARGET, "cannot requeue session {}: {error:#}", rec.id);
                return false;
            }
            self.store_cached(id, rec, &orig);
            true
        });
        if requeued {
            self.emit_updated(id);
        }
        requeued
    }

    /// Starts queued launches the ceilings admit without a session having ended; a no-op when the
    /// queue is empty or the manager is shutting down.
    pub fn drain_queue(self: &Arc<Self>) {
        if self.queue.depth() == 0 {
            return;
        }
        self.dequeue_next("", "");
    }

    /// Replays queued launches after a session ended, while the ceilings admit one; never panics.
    /// Entries without a workspace key wait on the project id.
    pub(super) fn dequeue_next(self: &Arc<Self>, workspace_key: &str, project_id: &str) {
        while !self.shutting_down.load(Ordering::SeqCst) {
            let Some(entry) = self.take_admissible(workspace_key, project_id) else {
                return;
            };
            if !self.replay_queued(entry) {
                return;
            }
        }
    }

    /// Removes the next queued launch the lane and global ceilings admit, by its own queue id.
    pub(super) fn take_admissible(
        &self,
        workspace_key: &str,
        project_id: &str,
    ) -> Option<QueuedLaunch> {
        let gate = lock(&self.admission);
        let (writer_keys, read_only_keys) = self.running_lane_keys();
        let gateway = aidp_core::settings::current().gateway.clone();
        if crate::queue::admit_global(lock(&self.live).len(), gateway.max_live_sessions())
            == Admission::Queue
        {
            return None;
        }
        let lane_admits = |key: &str, c: &QueuedLaunch| {
            let lane = QueuedLane::deserialize(&c.request).unwrap_or_default();
            crate::queue::admit_lane(
                crate::models::lane_request::LaneRequest {
                    workspace_key: key,
                    read_only: lane
                        .permission_mode
                        .as_deref()
                        .is_some_and(|mode| PermissionMode::Plan.is_named(mode)),
                    shared_writer_group: lane.shared_writer_group.as_deref(),
                },
                &writer_keys,
                &read_only_keys,
                gateway.read_only_sessions(),
            ) == Admission::Start
        };
        let waiting = self.queue.list(None);
        let own = next_queued(&waiting, workspace_key, project_id)
            .filter(|c| lane_admits(workspace_key, c));
        let candidate = own.or_else(|| {
            waiting.iter().find(|c| {
                let key = c.workspace_key.clone().or_else(|| {
                    self.projects
                        .get(&c.project_id)
                        .map(|project| project_workspace(&project.path).key())
                });
                key.is_some_and(|key| lane_admits(&key, c))
            })
        })?;
        let entry = self.queue.take(&candidate.id);
        drop(gate);
        entry
    }

    /// Launches the session of a claimed entry and emits `session.dequeued`; a failure ends it `failed`.
    /// False when the ceilings sent it back to waiting.
    pub(super) fn replay_queued(self: &Arc<Self>, entry: QueuedLaunch) -> bool {
        let project_id = entry.project_id.clone();
        let outcome = serde_json::from_value::<StartRequest>(entry.request.clone())
            .map_err(anyhow::Error::from)
            .and_then(|req| self.launch(entry.id.clone(), req, Some(entry.clone())));
        match outcome {
            Ok(Launch::Started(rec)) => {
                self.bus.emit(
                    SESSION_DEQUEUED_EVENT,
                    json!(SessionDequeued {
                        session_id: Some(&rec.id),
                        ..SessionDequeued::new(&entry.id, &project_id, DequeueReason::Started)
                    }),
                );
                true
            }
            Ok(Launch::Queued(waiting)) => {
                self.requeue_if_queued(*waiting);
                false
            }
            Err(error) if is_queued_session_gone(&error) => true,
            Err(error)
                if self.shutting_down.load(Ordering::SeqCst)
                    && self.requeue_if_queued(entry.clone()) =>
            {
                warn!(target: SESSIONS_LOG_TARGET, session = %entry.id, %error, "queued launch left queued at shutdown");
                false
            }
            Err(error) => {
                error!(target: SESSIONS_LOG_TARGET,
                    "queued launch {} for project {project_id} failed to start: {error}",
                    entry.id
                );
                let text = error.to_string();
                let record_error =
                    |record: &mut SessionRecord| record.last_text = Some(text.clone());
                let _ = self.transition_best_effort(
                    &entry.id,
                    SessionEvent::LaunchFailed,
                    record_error,
                );
                self.emit_updated(&entry.id);
                self.bus.emit(
                    SESSION_DEQUEUED_EVENT,
                    json!(SessionDequeued {
                        error: Some(&text),
                        ..SessionDequeued::new(&entry.id, &project_id, DequeueReason::Failed)
                    }),
                );
                true
            }
        }
    }

    /// Lists `entry` again when its session is still `queued`; false when it left that status or is gone.
    pub(super) fn requeue_if_queued(&self, entry: QueuedLaunch) -> bool {
        let idx = lock(&self.index);
        let queued = idx
            .get(&entry.id)
            .is_some_and(|record| record.status == SessionStatus::Queued);
        if queued {
            self.queue.requeue(entry);
        }
        queued
    }

    pub fn queue_list(&self, project_id: Option<&str>) -> Vec<Value> {
        self.queue
            .list(project_id)
            .iter()
            .map(QueuedLaunch::public)
            .collect()
    }

    pub fn queue_depth(&self) -> usize {
        self.queue.depth()
    }

    pub fn queue_promote(&self, id: &str) -> Option<Value> {
        self.queue.promote(id).map(|q| q.public())
    }

    /// Cancels a waiting launch: a session that never started is deleted with its rows, one that
    /// already ran (a restart requeued it) ends `cancelled` and keeps its record and events.
    pub fn queue_cancel(&self, id: &str) -> anyhow::Result<Option<Value>> {
        let _gate = lock(&self.admission);
        if self.snapshot(id).is_some_and(|record| record.has_run()) {
            return self.end_queued(id);
        }
        self.discard_queue_entry(id)
    }

    /// Takes back a launch [`Self::start`] queued, for a caller that asks again later.
    /// `false`: the queue already started it, so the caller follows the session `id`.
    pub fn withdraw_queued(&self, id: &str) -> anyhow::Result<bool> {
        match self.queue_cancel(id) {
            Ok(Some(_)) => Ok(true),
            Ok(None) => Ok(self.get(id).is_none()),
            Err(error) => Err(anyhow::Error::new(CarriedError::new(LaunchNotWithdrawn {
                id: id.to_string(),
                cause: format!("{error:#}"),
            }))),
        }
    }

    /// [`Self::queue_cancel`] that deletes the session whatever it did before.
    pub(super) fn queue_discard(&self, id: &str) -> anyhow::Result<Option<Value>> {
        let _gate = lock(&self.admission);
        self.discard_queue_entry(id)
    }

    /// Ends the queued session `id` that already ran as `cancelled`; the admission gate is held.
    pub(super) fn end_queued(&self, id: &str) -> anyhow::Result<Option<Value>> {
        let Some(entry) = self.queue.take(id) else {
            return Ok(None);
        };
        if !matches!(
            self.transition(id, SessionEvent::Cancel, |_| {}),
            Some(Ok(_))
        ) {
            self.queue.requeue(entry);
            bail!(LAUNCH_NOT_SAVED);
        }
        self.bus.emit(
            SESSION_DEQUEUED_EVENT,
            json!(SessionDequeued::new(
                &entry.id,
                &entry.project_id,
                DequeueReason::Cancelled
            )),
        );
        self.emit_updated(id);
        Ok(Some(entry.public()))
    }

    /// Deletes the never-started session of queue entry `id` with its rows; the admission gate is held.
    pub(super) fn discard_queue_entry(&self, id: &str) -> anyhow::Result<Option<Value>> {
        let Some(cancelled) = self.queue.cancel(id)? else {
            return Ok(None);
        };
        lock(&self.index).remove(id);
        let _ = std::fs::remove_file(self.events_file(id));
        self.remove_session_files(id);
        Ok(Some(cancelled.public()))
    }

    /// Deletes the `queued` session `record` that no list holds any more (its launch was claimed); the admission gate is held.
    pub(super) fn discard_queued(&self, record: &SessionRecord) -> anyhow::Result<()> {
        {
            let mut idx = lock(&self.index);
            crate::session_db::delete(&self.database, &record.id)?;
            idx.remove(&record.id);
        }
        let _ = std::fs::remove_file(self.events_file(&record.id));
        self.remove_session_files(&record.id);
        self.bus.emit(
            SESSION_DEQUEUED_EVENT,
            json!(SessionDequeued::new(
                &record.id,
                &record.project_id,
                DequeueReason::Cancelled
            )),
        );
        Ok(())
    }
}

/// The launch that `dequeue_next` would take: one waiting on the workspace, else on the project.
pub(super) fn next_queued<'a>(
    waiting: &'a [QueuedLaunch],
    workspace_key: &str,
    project_id: &str,
) -> Option<&'a QueuedLaunch> {
    [workspace_key, project_id]
        .into_iter()
        .find_map(|key| waiting.iter().find(|entry| entry.admission_key() == key))
}

/// Turns each entry of a legacy `queue.json` into a queued session with its replay row, then renames
/// the file `queue.json.imported`. An unreadable file is left in place and reported by
/// `unreadable_documents`.
pub(super) fn import_queue_file(
    database: &aidp_state::db::StateDb,
    state_dir: &Path,
    projects: &Projects,
) {
    let file = state_dir.join(crate::queue::QUEUE_FILE);
    let entries = match aidp_gateway_base::store::read_json_checked::<Vec<QueuedLaunch>>(&file) {
        Ok(Some(entries)) => entries,
        Ok(None) => return,
        Err(error) => {
            warn!(target: SESSIONS_LOG_TARGET, "{} is left untouched: {error}", file.display());
            return;
        }
    };
    for entry in &entries {
        match crate::session_db::exists(database, &entry.id) {
            Ok(false) => {}
            Ok(true) => {
                warn!(target: SESSIONS_LOG_TARGET,
                    "queued launch {} not imported: a session has that id",
                    entry.id
                );
                continue;
            }
            Err(error) => {
                warn!(target: SESSIONS_LOG_TARGET, "{} is left untouched: {error}", file.display());
                return;
            }
        }
        let mut entry = entry.clone();
        if aidp_util::time::millis_of(&entry.queued_at).is_none() {
            entry.queued_at = now_iso();
        }
        let entry = &entry;
        let request: StartRequest =
            serde_json::from_value(entry.request.clone()).unwrap_or_default();
        let cwd = projects
            .get(&entry.project_id)
            .map(|project| project.path)
            .unwrap_or_default();
        let record = SessionRecord {
            mcp_config_id: None,
            id: entry.id.clone(),
            provider: None,
            provider_session_id: None,
            project_id: entry.project_id.clone(),
            project_name: entry.project_name.clone(),
            cwd,
            engine: entry.engine.clone(),
            template_id: entry.template_id.clone(),
            target: entry.target.clone(),
            inputs: None,
            prompt: request.prompt.clone().unwrap_or_default(),
            permission_mode: request.permission_mode.clone().unwrap_or_default(),
            effective_permission_mode: None,
            model: None,
            effort: None,
            max_budget_usd: None,
            status: SessionStatus::Queued,
            started_at: entry.queued_at.clone(),
            ended_at: None,
            last_activity_at: None,
            exit_code: None,
            claude_session_id: None,
            resumed_from: None,
            resumed: false,
            cost_usd: None,
            cost_base_usd: None,
            turns: 0,
            last_text: None,
            pending_question: None,
            origin: entry.origin.clone(),
            automation_id: None,
            automation_run_id: None,
            workflow_run_id: None,
            event_count: 0,
            auto_close: false,
            usage: None,
            title: resolve_title(&request),
            pinned: false,
            archived: false,
            unread: false,
            color: None,
            icon: None,
            start_sha: None,
            context_from: None,
            chain_depth: None,
            workspace: None,
            warnings: Vec::new(),
            headless: false,
            context: None,
            tasks: Vec::new(),
        };
        let saved = crate::session_db::save_queued(database, &record, entry);
        if let Err(error) = saved {
            warn!(target: SESSIONS_LOG_TARGET, "queued launch {} not imported: {error:#}", entry.id);
        }
    }
    let imported = file.with_file_name(format!(
        "{}{QUEUE_IMPORTED_SUFFIX}",
        crate::queue::QUEUE_FILE
    ));
    if let Err(error) = std::fs::rename(&file, &imported) {
        warn!(target: SESSIONS_LOG_TARGET, "{} not renamed after its import: {error}", file.display());
    }
}

fn is_queued_session_gone(error: &anyhow::Error) -> bool {
    error.downcast_ref::<CarriedError>().is_some_and(|carried| {
        matches!(
            carried.downcast_ref(),
            Some(SessionError::QueuedSessionGone)
        )
    })
}
