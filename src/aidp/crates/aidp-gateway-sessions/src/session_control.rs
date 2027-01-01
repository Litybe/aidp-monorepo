//! The control side of the session manager: reply, interrupt, cancel, delete and shutdown.

use super::*;
use crate::bounded_base64::{decode_base64_bounded, Base64Refusal};
use crate::models::object_view::ObjectView;
use crate::models::reply_answer::ReplyAnswer;
use crate::models::reply_body::ReplyBody;
use aidp_core::domain_error::DomainError;
use aidp_gateway_base::models::constants::uploads::MAX_UPLOAD_BYTES;
use aidp_util::first_free::first_free;

const IMAGES_LABEL: &str = "images";

fn is_busy(error: &anyhow::Error) -> bool {
    matches!(error.downcast_ref(), Some(AgentError::Busy(_)))
}

impl SessionManager {
    pub(super) fn live_of(&self, id: &str) -> anyhow::Result<Arc<Live>> {
        lock(&self.live)
            .get(id)
            .cloned()
            .ok_or_else(|| DomainError::Conflict("session not running".to_string()).into())
    }

    /// The live agent, cloned out of its mutex so a blocking call never holds the lock `cancel` needs.
    pub(super) fn agent(live: &Live) -> Option<Arc<dyn AgentControl>> {
        lock(&live.handle).clone()
    }

    /// Runs `send` on the live agent of `live`; a session whose agent has exited has no input left.
    pub(super) fn with_agent<T>(
        live: &Live,
        send: impl FnOnce(&dyn AgentControl) -> Result<T, AgentError>,
    ) -> anyhow::Result<T> {
        let handle = Self::agent(live).ok_or_else(|| anyhow!(INPUT_CLOSED_MESSAGE))?;
        Ok(send(handle.as_ref())?)
    }

    /// `{ text }` for a free message, `{ answers: { "<question>": { answer, note? } } }` for a pending gate.
    pub fn reply(&self, id: &str, body: &Value) -> anyhow::Result<()> {
        let live = self.live_of(id)?;
        let rec = self
            .snapshot(id)
            .ok_or_else(|| anyhow!(SESSION_NOT_FOUND))?;
        let reply = ReplyBody::of(body);
        if let Some(expected) = &reply.tool_use_id {
            let pending_id = rec
                .pending_question
                .as_ref()
                .map(|question| question.tool_use_id.as_str());
            if expected.as_str().is_none() || expected.as_str() != pending_id {
                return Err(AgentError::InvalidReply(
                    crate::models::constants::question_reply::STALE_QUESTION.to_string(),
                )
                .into());
            }
        }
        if let Some(pq) = rec
            .pending_question
            .as_ref()
            .filter(|question| question.permission_request_id.is_some())
            .cloned()
        {
            let request_id = pq.permission_request_id.as_deref().unwrap_or_default();
            let wording = crate::models::hosted_permission_wording::HostedPermissionWording::new(
                self.provider_label(id),
            );
            let chosen = reply
                .answers
                .get(wording.question())
                .map(ReplyAnswer::of)
                .unwrap_or_default();
            let answer = chosen
                .answer
                .as_str()
                .ok_or_else(|| AgentError::InvalidReply(wording.invalid_answer()))?;
            let allow = match answer {
                hosted_permission::ALLOW => true,
                hosted_permission::DENY => false,
                _ => return Err(AgentError::InvalidReply(wording.invalid_answer()).into()),
            };
            let handle = Self::agent(&live).ok_or_else(|| anyhow!(wording.invalid_request()))?;
            let popped = {
                let mut requests = lock(&live.permission_requests);
                let matches_front = requests.front().is_some_and(|req| req.id == request_id);
                let popped = matches_front.then(|| requests.pop_front()).flatten();
                self.clear_question(id);
                popped
            };
            if let Err(error) = handle.reply_permission(request_id, allow) {
                let mut requests = lock(&live.permission_requests);
                if let Some(req) = popped {
                    requests.push_front(req);
                }
                self.restore_question_if_empty(id, pq);
                return Err(error.into());
            }
            self.push_event(id, &live, json!({ "kind": SessionEventKind::UserReply, "toolUseId": request_id, "answers": reply.answers }));
            if let Some(record) = self.snapshot(id) {
                self.bus
                    .emit(SESSION_ANSWERED_EVENT, Self::summary(&record));
            }
            self.show_hosted_permission(id, &live);
            return Ok(());
        }
        let attachments = parse_attachments(body)?;
        let images = crate::attachments::validate_and_build(&attachments)
            .map_err(|error| anyhow::Error::new(ApiRefusal::from(error)))?;
        if let (Some(pq), Some(answers)) = (
            rec.pending_question.clone(),
            Some(&reply.answers).filter(|answers| answers.is_object()),
        ) {
            let answered = agent_answers(&pq.questions, answers);
            let answered_id = pq.control_request_id.as_deref().unwrap_or(&pq.tool_use_id);
            self.clear_question(id);
            if let Err(error) = Self::with_agent(&live, |handle| {
                handle.answer_question(answered_id, &answered)
            }) {
                self.restore_question_if_empty(id, pq);
                return Err(error);
            }
            self.push_event(
                id,
                &live,
                json!({ "kind": SessionEventKind::UserReply, "toolUseId": pq.tool_use_id, "answers": answers }),
            );
            if let Some(rec) = self.snapshot(id) {
                self.bus.emit(SESSION_ANSWERED_EVENT, Self::summary(&rec));
            }
            self.show_hosted_permission(id, &live);
            return Ok(());
        }
        let text = reply.text.as_str().filter(|t| !t.trim().is_empty());
        if text.is_some() || !images.is_empty() {
            let event = UserMessageEvent {
                kind: SessionEventKind::UserMessage,
                text: text.unwrap_or_default().to_string(),
                attachments: images.len(),
            };
            let inline = images.clone();
            if rec.status == SessionStatus::Idle {
                self.checkpoint_turn(&rec, text.unwrap_or(IMAGES_LABEL));
            }
            let resumed = self
                .transition_best_effort(id, SessionEvent::MessageSent, |_| {})
                .is_some_and(|result| result.is_ok());
            let mut held = lock(&live.held);
            let sent = Self::with_agent(&live, |handle| {
                handle.send_message(text.unwrap_or_default(), &images)
            });
            if resumed && sent.is_err() {
                let _ = self.transition_best_effort(id, SessionEvent::TurnEnded, |_| {});
            }
            let sent = match sent {
                Err(error) if is_busy(&error) => {
                    held.push((text.unwrap_or_default().to_string(), images));
                    Ok(())
                }
                other => other,
            };
            drop(held);
            if let Err(error) = sent {
                self.push_event(
                    id,
                    &live,
                    json!({ "kind": SessionEventKind::Error, "message": error.to_string() }),
                );
                return Err(error);
            }
            // Persisted only after a successful send: no ghost message on error.
            self.push_event(id, &live, serde_json::to_value(event)?);
            self.emit_updated(id);
            if !inline.is_empty() {
                self.push_images(id, &live, None, None, &inline, "");
            }
            return Ok(());
        }
        bail!("text or answers required")
    }

    /// Keeps the files as they are before the next turn of `record`; a message joining a running turn keeps none.
    fn checkpoint_turn(&self, record: &SessionRecord, label: &str) {
        if let Err(error) = crate::session_checkpoints::create_checkpoint_on(
            self.runner.as_ref(),
            Path::new(&record.cwd),
            &record.id,
            record.turns.saturating_add(1),
            label,
        ) {
            warn!(target: SESSIONS_LOG_TARGET, session = %record.id, %error, "cannot create turn checkpoint");
        }
    }

    /// Sends the messages held during the turn that ended as one; an agent still busy keeps them for the next try.
    pub(super) fn send_held(&self, id: &str, live: &Live) {
        let mut held = lock(&live.held);
        if held.is_empty() {
            return;
        }
        let Some(record) = self
            .snapshot(id)
            .filter(|record| record.status == SessionStatus::Idle)
        else {
            return;
        };
        let texts: Vec<&str> = held
            .iter()
            .map(|(text, _)| text.as_str())
            .filter(|text| !text.is_empty())
            .collect();
        let text = texts.join(HELD_MESSAGE_SEPARATOR);
        let images: Vec<AgentImage> = held.iter().flat_map(|(_, images)| images.clone()).collect();
        self.checkpoint_turn(&record, if text.is_empty() { IMAGES_LABEL } else { &text });
        let _ = self.transition_best_effort(id, SessionEvent::MessageSent, |_| {});
        if let Err(error) = Self::with_agent(live, |handle| handle.send_message(&text, &images)) {
            let _ = self.transition_best_effort(id, SessionEvent::TurnEnded, |_| {});
            if is_busy(&error) {
                return;
            }
            self.push_event(
                id,
                live,
                json!({ "kind": SessionEventKind::Error, "message": error.to_string() }),
            );
        }
        held.clear();
        drop(held);
        self.emit_updated(id);
    }

    /// Stores the model and effort of session `id`; the event updates the stream.
    pub fn set_model(
        &self,
        id: &str,
        model: Option<String>,
        effort: Option<String>,
    ) -> anyhow::Result<()> {
        self.update(id, |record| {
            if model.is_some() {
                record.model = model.clone();
            }
            if effort.is_some() {
                record.effort = effort.clone();
            }
        })
        .ok_or_else(|| anyhow!(SESSION_NOT_FOUND))?;
        if let Ok(live) = self.live_of(id) {
            self.push_event(
                id,
                &live,
                json!({ "kind": SessionEventKind::Model, "model": model, "effort": effort }),
            );
        }
        self.emit_updated(id);
        Ok(())
    }

    /// Saves an uploaded non-image file under `<id>.uploads/` and returns its path.
    pub fn save_upload(
        &self,
        id: &str,
        filename: &str,
        data_base64: &str,
    ) -> anyhow::Result<PathBuf> {
        self.snapshot(id)
            .ok_or_else(|| anyhow!(SESSION_NOT_FOUND))?;
        self.write_upload(id, filename, data_base64)
    }

    /// Writes an upload of session `id`, which a launch does before the session exists.
    pub(super) fn write_upload(
        &self,
        id: &str,
        filename: &str,
        data_base64: &str,
    ) -> anyhow::Result<PathBuf> {
        let bytes =
            decode_base64_bounded(data_base64, MAX_UPLOAD_BYTES).map_err(
                |refusal| match refusal {
                    Base64Refusal::Invalid => anyhow!(refusal),
                    Base64Refusal::TooLarge => anyhow!("file exceeds {MAX_UPLOAD_BYTES} bytes"),
                },
            )?;
        let dir = self.uploads_dir(id);
        std::fs::create_dir_all(&dir)?;
        let name = sanitize_filename(filename);
        let path = first_free(|copy| match copy {
            1 => dir.join(&name),
            _ => dir.join(format!("{copy}-{name}")),
        });
        std::fs::write(&path, bytes)?;
        Ok(path)
    }

    /// Interrupt the current turn, keeping the session alive.
    pub fn interrupt(&self, id: &str) -> anyhow::Result<()> {
        let live = self.live_of(id)?;
        Self::with_agent(&live, |handle| handle.interrupt())?;
        self.push_event(
            id,
            &live,
            json!({ "kind": SessionEventKind::Log, "text": INTERRUPTED_LOG, "stream": SYSTEM_STREAM }),
        );
        Ok(())
    }

    /// Hands an automatic session to the user: it stops working and stays open after its turns.
    /// Its run keeps waiting until `hand_back`. A session asking a question is not interrupted.
    pub fn take_over(&self, id: &str) -> anyhow::Result<()> {
        let live = self.live_of(id)?;
        let record = self
            .snapshot(id)
            .filter(|record| record.is_automatic() && record.auto_close)
            .ok_or_else(|| DomainError::Conflict(NOT_AUTOMATIC.to_string()))?;
        if record.session_id_for_resume().is_none() {
            return Err(DomainError::Conflict(STILL_STARTING.to_string()).into());
        }
        self.update(id, |record| record.auto_close = false);
        if record.status != SessionStatus::WaitingUser {
            if let Err(error) = Self::with_agent(&live, |handle| handle.interrupt()) {
                let status = self.update(id, |record| {
                    record.auto_close = true;
                    record.status
                });
                if status == Some(SessionStatus::Idle) {
                    Self::close_input(&live);
                }
                return Err(error);
            }
        }
        self.push_event(
            id,
            &live,
            json!({ "kind": SessionEventKind::Log, "text": TAKEN_OVER_LOG, "stream": SYSTEM_STREAM }),
        );
        self.emit_updated(id);
        Ok(())
    }

    /// Gives a taken over session back to its run: it ends now when idle, else after its turn.
    /// The turn cut by `take_over` is no failure: the run judges the reply itself.
    pub fn hand_back(&self, id: &str) -> anyhow::Result<()> {
        let live = self.live_of(id)?;
        self.snapshot(id)
            .filter(|record| record.is_automatic() && !record.auto_close)
            .ok_or_else(|| DomainError::Conflict(NOT_TAKEN_OVER.to_string()))?;
        let status = self.update(id, |record| {
            record.auto_close = true;
            record.status
        });
        self.push_event(
            id,
            &live,
            json!({ "kind": SessionEventKind::Log, "text": HANDED_BACK_LOG, "stream": SYSTEM_STREAM }),
        );
        self.emit_updated(id);
        if status == Some(SessionStatus::Idle) {
            live.last_turn_error.store(false, Ordering::SeqCst);
            *lock(&live.provider_error) = None;
            Self::close_input(&live);
        }
        Ok(())
    }

    pub fn cancel(&self, id: &str) -> anyhow::Result<()> {
        let Ok(live) = self.live_of(id) else {
            if self.queue_cancel(id)?.is_some() {
                return Ok(());
            }
            return self.cancel_unlaunched(id, true);
        };
        let effects = match self.transition_best_effort(id, SessionEvent::Cancel, |_| {}) {
            Some(Ok(effects)) => effects,
            _ => return Ok(()),
        };
        Self::close_input(&live);
        if kills_agent(&effects) {
            let attached = lock(&live.handle).is_some();
            Self::cancel_agent(&live)?;
            if !attached {
                let exited = SessionEvent::Exited { success: false };
                let _ = self.transition_best_effort(id, exited, |_| {});
            }
        }
        self.emit_updated(id);
        Ok(())
    }

    /// Cancels a session with no live agent: a queued one whose launch was claimed is deleted (or
    /// ended `cancelled` when `keep_run` and it already ran), one stuck starting ends cancelled.
    /// The gate keeps the launch from spawning while it decides.
    pub(super) fn cancel_unlaunched(&self, id: &str, keep_run: bool) -> anyhow::Result<()> {
        let gate = lock(&self.admission);
        if self.is_running(id) {
            drop(gate);
            return self.cancel(id);
        }
        match self.snapshot(id) {
            Some(record) if record.status == SessionStatus::Queued => {
                if keep_run && record.has_run() {
                    let cancelled = self.transition_best_effort(id, SessionEvent::Cancel, |_| {});
                    drop(gate);
                    if matches!(cancelled, Some(Ok(_))) {
                        self.emit_updated(id);
                    }
                    return Ok(());
                }
                self.discard_queued(&record)
            }
            Some(record) if record.status == SessionStatus::Starting => {
                let exited = SessionEvent::Exited { success: false };
                let _ = self.transition_best_effort(id, SessionEvent::Cancel, |_| {});
                let _ = self.transition_best_effort(id, exited, |_| {});
                drop(gate);
                self.emit_updated(id);
                Ok(())
            }
            _ => {
                drop(gate);
                self.live_of(id).map(|_| ())
            }
        }
    }

    pub fn delete(&self, id: &str) -> Result<bool, String> {
        if !self.is_running(id) {
            match self.queue_discard(id) {
                Ok(Some(_)) => return Ok(true),
                Ok(None) => {}
                Err(error) => {
                    warn!(target: SESSIONS_LOG_TARGET, session = %id, "cannot delete queued session: {error:#}");
                    return Ok(false);
                }
            }
            let unlaunched = {
                let _gate = lock(&self.admission);
                self.snapshot(id)
                    .filter(|_| !self.is_running(id))
                    .map(|record| record.status)
            };
            match unlaunched {
                Some(SessionStatus::Starting) => return Ok(false),
                Some(SessionStatus::Queued) => {
                    return Ok(self.cancel_unlaunched(id, false).is_ok())
                }
                _ => {}
            }
        }
        let record = self.snapshot(id);
        if self.is_running(id) {
            let _ = self.cancel(id);
        }
        if let Some(record) = record {
            let key = workspace_key_of(&record);
            match crate::session_db::workspace_in_use(&self.database, &key, &record.id) {
                Ok(false) => self.release_session_workspace(&record)?,
                Ok(true) => {}
                Err(error) => {
                    warn!(target: SESSIONS_LOG_TARGET, session = %record.id, %error, "workspace left in place");
                }
            }
        }
        let stored = crate::session_db::delete(&self.database, id)
            .map_err(|error| format!("cannot delete the session: {error:#}"))?;
        let cached = lock(&self.index).remove(id).is_some();
        if !cached && !stored {
            return Ok(false);
        }
        self.close_events(id);
        let _ = std::fs::remove_file(self.events_file(id));
        self.remove_session_files(id);
        Ok(true)
    }

    /// Drop every `orphaned` session and return the purged ids.
    /// Never call `self.delete()` here: it locks the index and would deadlock.
    pub fn purge_orphaned(&self) -> Vec<String> {
        let mut ids = crate::session_db::orphaned_ids(&self.database).unwrap_or_else(|error| {
            warn!(target: SESSIONS_LOG_TARGET, "orphaned sessions not purged: {error:#}");
            Vec::new()
        });
        {
            let mut idx = lock(&self.index);
            ids.retain(|id| match crate::session_db::delete(&self.database, id) {
                Ok(_) => {
                    idx.remove(id);
                    true
                }
                Err(error) => {
                    warn!(target: SESSIONS_LOG_TARGET, session = %id, "session not purged: {error:#}");
                    false
                }
            });
        }
        ids.sort();
        if ids.is_empty() {
            return ids;
        }
        for id in &ids {
            let _ = std::fs::remove_file(self.events_file(id));
            self.remove_session_files(id);
        }
        self.bus.emit(
            EVENT_PURGED,
            json!({ "count": ids.len(), "sessionIds": ids }),
        );
        ids
    }

    /// Ends the live agent's input; a provider that cannot is cancelled instead.
    pub(super) fn close_input(live: &Live) {
        if let Some(handle) = Self::agent(live) {
            if let Err(error) = handle.close_input() {
                warn!(target: SESSIONS_LOG_TARGET, "cannot close the agent input, cancelling the agent instead: {error}");
                let _ = handle.cancel();
            }
        }
    }

    /// Stops the live agent and waits for its exit; the reason it reported, `None` when it had already exited.
    pub(super) fn cancel_agent(live: &Live) -> anyhow::Result<Option<ExitReason>> {
        let Some(handle) = Self::agent(live) else {
            return Ok(None);
        };
        handle.cancel()?;
        Ok(Some(handle.wait()?))
    }

    /// Mark the manager as shutting down and kill every live child.
    /// Holds the `admission` gate so a just-admitted session is fully registered first.
    pub fn shutdown(&self) {
        if let Err(error) = self.try_shutdown() {
            warn!(target: SESSIONS_LOG_TARGET, %error, "session manager shutdown could not confirm every agent stopped");
        }
    }

    /// Confirms agent cancellation and exit, retaining failed live handles for a retry.
    pub fn try_shutdown(&self) -> anyhow::Result<()> {
        let gate = lock(&self.admission);
        self.shutting_down.store(true, Ordering::SeqCst);
        let ids: Vec<String> = lock(&self.live).keys().cloned().collect();
        drop(gate);
        let mut lives = Vec::new();
        for id in ids {
            if let Ok(live) = self.live_of(&id) {
                lives.push((id, live));
            }
        }
        let failures = Mutex::new(Vec::new());
        thread::scope(|scope| {
            for (id, live) in &lives {
                let failures = &failures;
                scope.spawn(move || match Self::cancel_agent(live) {
                    Ok(stopped) => {
                        let killed = stopped == Some(ExitReason::Cancelled);
                        if !self.requeue_for_restart(id, killed) {
                            let event = SessionEvent::DaemonRestarted { resumable: false };
                            let orphaned = self.transition_best_effort(id, event, |_| {});
                            if matches!(orphaned, Some(Ok(_))) {
                                self.emit_updated(id);
                            }
                        }
                        lock(&live.handle).take();
                    }
                    Err(error) => {
                        lock(failures).push(format!("{id}: {error}"));
                    }
                });
            }
        });
        for (_, live) in &lives {
            lock(&live.log).flush();
        }
        let failures = lock(&failures);
        anyhow::ensure!(failures.is_empty(), "{}", failures.join("; "));
        Ok(())
    }
}

pub(super) fn apply_machine(
    record: &mut SessionRecord,
    event: SessionEvent,
) -> Result<Vec<SessionEffect>, SessionReject> {
    let state = SessionMachineState {
        status: record.status,
        resumed: record.resumed,
    };
    let (next, effects) = SessionMachine::advance(state, event)?;
    record.status = next.status;
    record.resumed = next.resumed;
    if next.status.is_final() && record.ended_at.is_none() {
        record.ended_at = Some(now_iso());
    }
    Ok(effects)
}

/// True when the effects ask to kill the agent; the other effects need no handler yet.
fn kills_agent(effects: &[SessionEffect]) -> bool {
    effects.iter().any(|effect| match effect {
        SessionEffect::KillAgent => true,
        SessionEffect::SpawnAgent | SessionEffect::NotifyEnded(_) => false,
    })
}

/// A bare file name: no directory part, no reserved character, never empty.
pub fn sanitize_filename(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = base
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().trim_start_matches('.').to_string();
    if clean.is_empty() {
        "file".to_string()
    } else {
        clean
    }
}

#[cfg(test)]
#[path = "../tests/unit/session_control_tests.rs"]
mod upload_tests;
