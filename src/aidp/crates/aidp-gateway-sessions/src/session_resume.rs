//! Which live sessions a clean daemon stop leaves queued, so the next start relaunches them.

use crate::models::constants::session_resume::{RESUME_MISSING, RESUME_UNSUPPORTED};
use crate::models::enums::SessionStatus;
use crate::projects::Projects;
use crate::queue::QueuedLaunch;
use crate::sessions::{workspace_key_of, SessionRecord, StartRequest};
use crate::time::now_iso;
use aidp_agents::config::LEGACY_PROVIDER;
use aidp_agents::{AgentError, AgentProvider};
use aidp_state::StateDb;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// A provider error as the daemon reports it: unknown ids and settings keep their HTTP status.
pub(crate) fn session_error(error: AgentError) -> anyhow::Error {
    if let Some(message) = error.config_message() {
        return aidp_core::DomainError::Config(message).into();
    }
    match error {
        AgentError::NotFound(message) => aidp_core::DomainError::NotFound(message).into(),
        other => other.into(),
    }
}

/// The provider session id a resumed `record` continues, once `provider` agrees it can.
pub fn resumable_session_id(
    record: &SessionRecord,
    provider: &Arc<dyn AgentProvider>,
) -> anyhow::Result<String> {
    if !provider.capabilities().resume {
        anyhow::bail!(RESUME_UNSUPPORTED);
    }
    let session_id = record
        .session_id_for_resume()
        .ok_or_else(|| anyhow::anyhow!(RESUME_MISSING))?;
    provider
        .validate_session_id(&session_id)
        .map_err(session_error)?;
    Ok(session_id)
}

/// The stored start request of `record` when a restart may relaunch it, else `None`.
///
/// Only a free-standing session whose provider resumes, with its provider session id,
/// its project and its workspace still there, budget left and not resumed before, qualifies.
pub fn relaunch_request(
    database: &StateDb,
    providers: &BTreeMap<String, Arc<dyn AgentProvider>>,
    projects: &Projects,
    record: &SessionRecord,
) -> Option<Value> {
    if !matches!(
        record.status,
        SessionStatus::Starting
            | SessionStatus::Running
            | SessionStatus::WaitingUser
            | SessionStatus::Idle
    ) {
        return None;
    }
    if record.resumed || !record.is_free_standing() || record.budget_spent() {
        return None;
    }
    let provider = providers.get(record.provider.as_deref().unwrap_or(LEGACY_PROVIDER))?;
    resumable_session_id(record, provider).ok()?;
    projects.get(&record.project_id)?;
    let workspace = record
        .workspace
        .as_ref()
        .map_or_else(|| PathBuf::from(&record.cwd), |found| found.path.clone());
    if !workspace.is_dir() {
        return None;
    }
    let request = crate::session_db::launch_request(database, &record.id)?;
    serde_json::from_value::<StartRequest>(request.clone()).ok()?;
    Some(request)
}

/// The queue entry that replays `request` for the resumed `record`.
pub fn queued_launch(record: &SessionRecord, request: Value) -> QueuedLaunch {
    QueuedLaunch {
        id: record.id.clone(),
        project_id: record.project_id.clone(),
        project_name: record.project_name.clone(),
        template_id: record.template_id.clone(),
        target: record.target.clone(),
        engine: record.engine.clone(),
        priority: 0,
        status: SessionStatus::Queued.as_str().to_string(),
        queued_at: now_iso(),
        origin: record.origin.clone(),
        workspace_key: Some(workspace_key_of(record)),
        reason: None,
        request,
    }
}
