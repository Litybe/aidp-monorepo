//! Which live sessions a clean daemon stop leaves queued, so the next start relaunches them.

use crate::models::constants::session_resume::{RESUME_MISSING, RESUME_UNSUPPORTED};
use crate::projects::Projects;
use crate::sessions::workspace_key_of;
use aidp_agents::config::LEGACY_PROVIDER;
use aidp_agents::AgentProvider;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::queued_launch::QueuedLaunch;
use aidp_gateway_base::models::{session_record::SessionRecord, start_request::StartRequest};
use aidp_gateway_base::time::now_iso;
use aidp_state::db::StateDb;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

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
    provider.validate_session_id(&session_id)?;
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
