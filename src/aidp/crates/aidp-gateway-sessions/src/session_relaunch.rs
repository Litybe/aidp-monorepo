//! Relaunching a session under its own id: another model, effort or mode, or a message after its end.

use super::session_launch::{checked_launch, kept_prompt};
use super::*;
use crate::models::constants::session_resume::{
    RELAUNCH_FAILED, RELAUNCH_NOT_ENDED, RELAUNCH_RUNNING, RESUME_UNSUPPORTED,
    RESUME_WORKSPACE_GONE,
};
use aidp_core::domain_error::DomainError;
use aidp_gateway_base::models::constants::session_checkpoints::{MODE_POLL_MS, MODE_WAIT_MS};
use aidp_gateway_base::models::start_request::StartRequest;
use std::time::Instant;

/// Marks a session as being relaunched until dropped.
struct RelaunchMark<'a> {
    relaunching: &'a Mutex<HashSet<String>>,
    id: &'a str,
}

impl Drop for RelaunchMark<'_> {
    fn drop(&mut self) {
        lock(self.relaunching).remove(self.id);
    }
}

impl SessionManager {
    /// True while session `id` is stopped only to start again under the same id.
    pub fn is_relaunching(&self, id: &str) -> bool {
        lock(&self.relaunching).contains(id)
    }

    /// Stops session `id` when it runs, then starts it again under the same id, its agent resuming its
    /// own conversation. `change` holds what differs; its `follow_up` is sent once the agent is back.
    pub fn relaunch(
        self: &Arc<Self>,
        id: &str,
        change: StartRequest,
    ) -> anyhow::Result<SessionRecord> {
        if !lock(&self.relaunching).insert(id.to_string()) {
            return Err(DomainError::Conflict(RELAUNCH_RUNNING.to_string()).into());
        }
        let _mark = RelaunchMark {
            relaunching: &self.relaunching,
            id,
        };
        let record = self
            .snapshot(id)
            .ok_or_else(|| DomainError::NotFound(SESSION_NOT_FOUND.to_string()))?;
        let request = self.relaunch_request(&record, change)?;
        let model = request
            .model
            .clone()
            .filter(|_| request.model != record.model);
        let effort = request
            .effort
            .clone()
            .filter(|_| request.effort != record.effort);
        if model.is_some() || effort.is_some() {
            self.set_model(id, model, effort)?;
        }
        if record.status.is_live() {
            self.cancel(id)?;
        }
        self.wait_released(id)?;
        let entry = self.reopen(id, request)?;
        self.replay_queued(entry);
        let record = self
            .snapshot(id)
            .ok_or_else(|| DomainError::NotFound(SESSION_NOT_FOUND.to_string()))?;
        if record.status == SessionStatus::Failed {
            bail!(record
                .last_text
                .unwrap_or_else(|| RELAUNCH_FAILED.to_string()));
        }
        Ok(record)
    }

    /// The checked launch of `record` with `change` applied; refuses before anything is stopped.
    fn relaunch_request(
        &self,
        record: &SessionRecord,
        change: StartRequest,
    ) -> anyhow::Result<StartRequest> {
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err(DomainError::ShuttingDown.into());
        }
        let provider = lock(&self.providers)
            .get(record.provider.as_deref().unwrap_or(LEGACY_PROVIDER))
            .cloned()
            .ok_or_else(|| anyhow!(RESUME_UNSUPPORTED))?;
        crate::session_resume::resumable_session_id(record, &provider)?;
        anyhow::ensure!(Path::new(&record.cwd).is_dir(), RESUME_WORKSPACE_GONE);
        let request = StartRequest {
            project_id: record.project_id.clone(),
            engine: Some(ENGINE_PROMPT.to_string()),
            prompt: kept_prompt(record),
            permission_mode: change
                .permission_mode
                .or_else(|| Some(record.permission_mode.clone())),
            model: change.model.or_else(|| record.model.clone()),
            effort: change.effort.or_else(|| record.effort.clone()),
            workspace: Some(crate::worktrees::path_workspace_request(Path::new(
                &record.cwd,
            ))),
            origin: Some(record.origin.clone()),
            limits: aidp_gateway_base::models::mcp_launch_limits::McpLaunchLimits {
                mcp_config_id: record.mcp_config_id.clone(),
                ..change.limits.clone()
            },
            headless: record.headless,
            ..change
        };
        checked_launch(&request)?;
        Ok(request)
    }

    /// Waits until the agent thread of session `id` is done with it.
    fn wait_released(&self, id: &str) -> anyhow::Result<()> {
        let deadline = Instant::now() + Duration::from_millis(MODE_WAIT_MS);
        while self.is_running(id) {
            if Instant::now() >= deadline {
                return Err(DomainError::Conflict(
                    "La session n'a pas pu être arrêtée à temps pour être relancée.".to_string(),
                )
                .into());
            }
            thread::sleep(Duration::from_millis(MODE_POLL_MS));
        }
        Ok(())
    }

    /// Moves the ended session `id` back to `queued` with the settings of `request`; its launch entry.
    fn reopen(&self, id: &str, request: StartRequest) -> anyhow::Result<QueuedLaunch> {
        let events = self.events(id);
        let cut = last_turn_was_cut(&events);
        let closed = self.close_cut_tools(id, &events);
        self.with_id_lock(id, || {
            let mut record = self
                .snapshot(id)
                .ok_or_else(|| DomainError::NotFound(SESSION_NOT_FOUND.to_string()))?;
            let previous = record.status;
            let event = SessionEvent::Relaunched;
            apply_machine(&mut record, event)
                .map_err(|_| DomainError::Conflict(RELAUNCH_NOT_ENDED.to_string()))?;
            record.ended_at = None;
            record.exit_code = None;
            record.event_count += closed;
            record.pending_question = None;
            record.effective_permission_mode = None;
            if let Some(mode) = &request.permission_mode {
                record.permission_mode.clone_from(mode);
            }
            if let Some(auto_close) = request.auto_close {
                record.auto_close = auto_close;
            }
            if cut {
                record.turns = record.turns.saturating_add(1);
            }
            let spent = record.cost_usd.unwrap_or(0.0);
            if let Some(more) = request.max_budget_usd {
                record.max_budget_usd = Some(spent + more);
            } else if record.budget_spent() {
                record.max_budget_usd = record.max_budget_usd.map(|max| spent + max);
            }
            let entry =
                crate::session_resume::queued_launch(&record, serde_json::to_value(&request)?);
            crate::session_db::save_requeued(&self.database, &record, previous, event, &entry)?;
            lock(&self.index).insert(id.to_string(), Arc::new(record));
            Ok(entry)
        })
    }

    /// Logs a failed result for each tool the stop cut, which would otherwise show as running for ever;
    /// returns how many events were written.
    fn close_cut_tools(&self, id: &str, events: &[Value]) -> u64 {
        let of_kind = |kind: SessionEventKind| {
            events
                .iter()
                .filter(move |event| event["kind"] == kind.as_str())
                .filter_map(|event| event["toolUseId"].as_str())
        };
        let ended: HashSet<&str> = of_kind(SessionEventKind::ToolResult).collect();
        let mut log = crate::models::event_log::EventLog::new(self.events_file(id));
        let mut closed = 0;
        for tool in of_kind(SessionEventKind::ToolUse).filter(|tool| !ended.contains(tool)) {
            let result = json!({
                "kind": SessionEventKind::ToolResult,
                "toolUseId": tool,
                "content": "Interrompu par la relance de la session.",
                "isError": true,
                "ts": now_ms(),
            });
            log.append(&result, true);
            closed += 1;
        }
        closed
    }
}

/// True when the last turn of `events` never ended. It still counts as a turn: the checkpoint of the
/// next message must not replace the one taken before the turn that was cut.
fn last_turn_was_cut(events: &[Value]) -> bool {
    let ended = SessionEventKind::TurnEnd.as_str();
    let working = [
        SessionEventKind::UserMessage.as_str(),
        SessionEventKind::Text.as_str(),
        SessionEventKind::ToolUse.as_str(),
        SessionEventKind::ToolResult.as_str(),
    ];
    events
        .iter()
        .rev()
        .filter_map(|event| event["kind"].as_str())
        .find(|kind| *kind == ended || working.contains(kind))
        != Some(ended)
}
