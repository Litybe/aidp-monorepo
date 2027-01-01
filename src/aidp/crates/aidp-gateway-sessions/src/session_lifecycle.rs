//! The lifecycle side of the session manager: persistence, state transitions, finish and end hooks.

use super::*;
use crate::models::session_summary::SessionSummary;

struct IdLockGuard<'a> {
    id_locks: &'a Mutex<HashMap<String, Arc<Mutex<()>>>>,
    id: &'a str,
    slot: Arc<Mutex<()>>,
}

impl Drop for IdLockGuard<'_> {
    fn drop(&mut self) {
        let mut locks = lock(self.id_locks);
        if Arc::strong_count(&self.slot) == 2 {
            locks.remove(self.id);
        }
    }
}

impl SessionManager {
    pub(super) fn save(&self, rec: &SessionRecord) {
        if let Err(e) = crate::session_db::save(&self.database, rec) {
            error!(target: SESSIONS_LOG_TARGET, "cannot save session {}: {e:#}", rec.id);
        }
    }

    pub(super) fn save_unless_unchanged(
        &self,
        rec: &SessionRecord,
        before: Option<String>,
    ) -> bool {
        let changed = before.is_none() || serde_json::to_string(rec).ok() != before;
        if changed {
            self.save(rec);
        }
        changed
    }

    /// Mutate a record, then persist it unless the closure left it unchanged, serialized per session id.
    pub(super) fn update<R>(&self, id: &str, f: impl FnOnce(&mut SessionRecord) -> R) -> Option<R> {
        self.with_id_lock(id, || {
            let orig = lock(&self.index).get(id).cloned();
            let mut rec = match &orig {
                Some(orig) => SessionRecord::clone(orig),
                None => crate::session_db::get(&self.database, id)?,
            };
            let before = serde_json::to_string(&rec).ok();
            let result = f(&mut rec);
            if self.save_unless_unchanged(&rec, before) {
                if let Some(orig) = &orig {
                    self.store_cached(id, rec, orig);
                }
            }
            self.evict_if_idle(id);
            Some(result)
        })
    }

    /// Runs `f` while holding the lock of session `id`, so two transitions of one id never overlap.
    /// The lock is taken before `index`, never the other way round; its map entry is dropped once unused.
    pub(super) fn with_id_lock<R>(&self, id: &str, f: impl FnOnce() -> R) -> R {
        let slot = lock(&self.id_locks)
            .entry(id.to_string())
            .or_default()
            .clone();
        let guard = IdLockGuard {
            id_locks: &self.id_locks,
            id,
            slot,
        };
        let _held = lock(&guard.slot);
        f()
    }

    /// Stores `rec` as the cached record of `id` unless it left the index meanwhile.
    /// Keeps the `last_text`, `last_activity_at` and `event_count` that the agent stream wrote since `orig` was read.
    pub(super) fn store_cached(&self, id: &str, mut rec: SessionRecord, orig: &Arc<SessionRecord>) {
        let mut idx = lock(&self.index);
        let Some(current) = idx.get(id) else {
            return;
        };
        if !Arc::ptr_eq(current, orig) {
            rec.event_count = rec.event_count.max(current.event_count);
            if current.last_activity_at > rec.last_activity_at {
                rec.last_activity_at.clone_from(&current.last_activity_at);
            }
            if current.last_text != orig.last_text && rec.last_text == orig.last_text {
                rec.last_text.clone_from(&current.last_text);
            }
        }
        idx.insert(id.to_string(), Arc::new(rec));
    }

    /// Runs `event` through the session machine, then saves the record and journals the move under the index lock.
    /// `None` when the session does not exist; a rejection, a failed write included, changes nothing.
    pub(super) fn transition(
        &self,
        id: &str,
        event: SessionEvent,
        extra: impl FnOnce(&mut SessionRecord),
    ) -> Option<Result<Vec<SessionEffect>, SessionReject>> {
        self.apply_transition(id, event, extra, true)
    }

    /// [`Self::transition`] that logs a failed write and still moves the in-memory record.
    pub(super) fn transition_best_effort(
        &self,
        id: &str,
        event: SessionEvent,
        extra: impl FnOnce(&mut SessionRecord),
    ) -> Option<Result<Vec<SessionEffect>, SessionReject>> {
        self.apply_transition(id, event, extra, false)
    }

    pub(super) fn apply_transition(
        &self,
        id: &str,
        event: SessionEvent,
        extra: impl FnOnce(&mut SessionRecord),
        require_save: bool,
    ) -> Option<Result<Vec<SessionEffect>, SessionReject>> {
        self.with_id_lock(id, || {
            let orig = lock(&self.index).get(id).cloned();
            let mut rec = match &orig {
                Some(rec) => SessionRecord::clone(rec),
                None => crate::session_db::get(&self.database, id)?,
            };
            let previous = rec.status;
            let effects = match apply_machine(&mut rec, event) {
                Ok(effects) => effects,
                Err(reject) => return Some(Err(reject)),
            };
            extra(&mut rec);
            let saved = crate::session_db::save_transition(&self.database, &rec, previous, event);
            if let Err(error) = saved {
                error!(target: SESSIONS_LOG_TARGET, "cannot save session {}: {error:#}", rec.id);
                if require_save {
                    return Some(Err(SessionReject::NotSaved));
                }
            }
            if let Some(orig) = &orig {
                self.store_cached(id, rec, orig);
            }
            self.evict_if_idle(id);
            Some(Ok(effects))
        })
    }

    /// Drops a final record that no live session uses from the in-memory index.
    pub(super) fn evict_if_idle(&self, id: &str) {
        let mut idx = lock(&self.index);
        let idle = idx
            .get(id)
            .is_some_and(|rec| crate::session_db::is_final(rec.status))
            && !lock(&self.live).contains_key(id);
        if idle {
            idx.remove(id);
        }
    }

    /// try_shutdown kills the agent then marks it orphaned, and this races that mark.
    /// Only an unsuccessful or cancelled exit during shutdown orphans; a successful one stays done.
    pub(super) fn finish(
        self: &Arc<Self>,
        id: &str,
        live: &Live,
        code: Option<i32>,
        cancelled: bool,
    ) {
        let err = live.last_turn_error.load(Ordering::SeqCst);
        live.workflow_stop.store(true, Ordering::SeqCst);
        if !std::mem::take(&mut *lock(&live.held)).is_empty() {
            self.push_event(
                id,
                live,
                json!({ "kind": SessionEventKind::Error, "message": HELD_MESSAGE_LOST }),
            );
        }
        let success = code == Some(0) && !err && !cancelled;
        let provider_error = lock(&live.provider_error).clone();
        let quota_error =
            !cancelled && !success && self.note_session_end(id, provider_error.as_deref());
        let record_exit = |r: &mut SessionRecord| {
            r.exit_code = code;
            r.ended_at.get_or_insert_with(now_iso);
            r.pending_question = None;
        };
        let shutting_down = self.shutting_down.load(Ordering::SeqCst);
        if shutting_down && self.requeue_for_restart(id, cancelled) {
            self.release_live(id);
            return;
        }
        let ended = if !success && shutting_down {
            SessionEvent::DaemonRestarted { resumable: false }
        } else {
            SessionEvent::Exited { success }
        };
        let moved = self.transition_best_effort(id, ended, record_exit);
        match moved {
            Some(Err(SessionReject::Illegal)) => {
                self.release_live(id);
                if let Some(rec) = self.snapshot(id) {
                    self.record_outcome(&rec, quota_error);
                }
                return;
            }
            Some(Err(_)) => {
                self.update(id, record_exit);
            }
            _ => {}
        }
        let rec = self.snapshot(id);
        let relaunching = self.is_relaunching(id);
        self.release_live(id);
        if let Some(rec) = rec {
            self.record_outcome(&rec, quota_error);
            let mut d = Self::summary(&rec);
            d["exitCode"] = json!(code);
            d["costUsd"] = json!(rec.cost_usd);
            d["turns"] = json!(rec.turns);
            d["lastText"] = json!(rec.last_text);
            d["usage"] = json!(rec.usage);
            if relaunching {
                d[SESSION_RELAUNCHING_KEY] = json!(true);
            }
            self.bus.emit(EVENT_SESSION_ENDED, d);
            self.run_end_hook(&rec);
            self.dequeue_next(&workspace_key_of(&rec), &rec.project_id);
        }
    }

    /// Forgets the live state of session `id` once its agent thread is done with it.
    pub(super) fn release_live(&self, id: &str) {
        let released = lock(&self.live).remove(id);
        if let Some(live) = released {
            lock(&live.log).close();
        }
        lock(&self.session_writer_groups).remove(id);
        self.evict_if_idle(id);
    }

    /// Takes and runs the hook registered for `rec`, outside every lock.
    pub(super) fn run_end_hook(&self, rec: &SessionRecord) {
        let hook = lock(&self.end_hooks).remove(&rec.id);
        if let Some(hook) = hook {
            hook(rec);
        }
    }

    /// Runs `hook` once when session `id` ends; at once when it already ended.
    pub fn on_end(&self, id: &str, hook: SessionEndHook) {
        lock(&self.end_hooks).insert(id.to_string(), hook);
        if let Some(rec) = self.snapshot(id).filter(|rec| rec.ended_at.is_some()) {
            self.run_end_hook(&rec);
        }
    }

    pub(super) fn snapshot(&self, id: &str) -> Option<SessionRecord> {
        let cached = lock(&self.index).get(id).cloned();
        cached
            .map(Arc::unwrap_or_clone)
            .or_else(|| crate::session_db::get(&self.database, id))
    }

    pub(super) fn summary(rec: &SessionRecord) -> Value {
        json!(SessionSummary {
            archived: rec.archived,
            automation_id: rec.automation_id.as_deref(),
            automation_run_id: rec.automation_run_id.as_deref(),
            context: rec.context.as_ref(),
            engine: &rec.engine,
            kind: rec.kind(),
            origin: &rec.origin,
            pinned: rec.pinned,
            project_id: &rec.project_id,
            project_name: &rec.project_name,
            resumed: rec.resumed,
            session_id: &rec.id,
            status: rec.status,
            target: rec.target.as_deref(),
            tasks: &rec.tasks,
            template_id: rec.template_id.as_deref(),
            title: rec.title.as_deref(),
            unread: rec.unread,
        })
    }
}
