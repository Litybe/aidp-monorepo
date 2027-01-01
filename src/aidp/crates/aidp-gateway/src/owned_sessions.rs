//! The registry of interactive sessions as the gateway uses it: each provider is handed its own
//! rows only, and a session several providers announce is kept under the one that owns it.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use aidp_agents::{AgentProvider, InteractiveRequest, OwnedSession};
use aidp_state::owned_sessions::OwnedSessionRow;

use crate::terminals::StartTerminalRequest;

/// The registry rows of `provider`; empty when the state database cannot be read.
pub fn rows_of(state_dir: &Path, provider: &str) -> Vec<OwnedSession> {
    let file = aidp_state::paths::db_path(state_dir);
    if !file.is_file() {
        return Vec::new();
    }
    let listed = aidp_state::db::StateDb::shared(&file)
        .and_then(|database| aidp_state::owned_sessions::list(&database, provider));
    match listed {
        Ok(rows) => rows
            .into_iter()
            .map(|row| OwnedSession {
                session_id: row.session_id,
                cwd: row.cwd,
                title: row.title,
                started_at_ms: row.started_at_ms,
            })
            .collect(),
        Err(error) => {
            tracing::warn!(%error, provider, "owned sessions not read");
            Vec::new()
        }
    }
}

/// Records that `provider` owns the session `session_id`.
pub fn record(
    state_dir: &Path,
    provider: &str,
    session_id: &str,
    cwd: &str,
    title: &str,
) -> anyhow::Result<()> {
    let database = aidp_state::db::StateDb::shared(&aidp_state::paths::db_path(state_dir))?;
    aidp_state::owned_sessions::record(
        &database,
        &OwnedSessionRow {
            provider: provider.to_string(),
            session_id: session_id.to_string(),
            cwd: cwd.to_string(),
            title: title.to_string(),
            started_at_ms: aidp_gateway_base::time::now_ms(),
        },
    )
}

/// The `(provider, session id)` pairs of `rows`, one entry per provider.
pub fn owner_pairs(rows: &[(String, Vec<OwnedSession>)]) -> HashSet<(String, String)> {
    rows.iter()
        .flat_map(|(provider, owned)| {
            owned
                .iter()
                .map(|row| (provider.clone(), row.session_id.clone()))
        })
        .collect()
}

/// `listed` without the answers of providers that do not own a session another provider also
/// announced and one of the announcers owns; a session no announcer owns is untouched.
pub fn keep_owners<T>(
    listed: Vec<(String, T)>,
    id_of: impl Fn(&T) -> &str,
    owners: &HashSet<(String, String)>,
) -> Vec<(String, T)> {
    let owned_ids: HashSet<String> = listed
        .iter()
        .filter(|(provider, item)| owners.contains(&(provider.clone(), id_of(item).to_string())))
        .map(|(_, item)| id_of(item).to_string())
        .collect();
    listed
        .into_iter()
        .filter(|(provider, item)| {
            !owned_ids.contains(id_of(item))
                || owners.contains(&(provider.clone(), id_of(item).to_string()))
        })
        .collect()
}

/// Turns a terminal request that names a provider and no program into the command that provider
/// gives; a request that carries its own program is left as the client built it.
pub fn resolve_command(
    request: &mut StartTerminalRequest,
    providers: &[Arc<dyn AgentProvider>],
) -> anyhow::Result<()> {
    if !request.program.trim().is_empty() || request.provider.is_empty() {
        return Ok(());
    }
    let provider = providers
        .iter()
        .find(|provider| provider.id() == request.provider)
        .ok_or_else(|| anyhow::anyhow!("unknown provider {}", request.provider))?;
    let command = provider.interactive_command(&InteractiveRequest {
        cwd: request.cwd.clone(),
        session_id: request
            .provider_session_id
            .clone()
            .or_else(|| request.claude_session_id.clone()),
        resume: request.resume,
        extra_args: std::mem::take(&mut request.args),
        model: request.model.clone().filter(|model| !model.is_empty()),
        effort: request.effort.clone().filter(|effort| !effort.is_empty()),
    })?;
    request.program = command.program;
    request.args = command.args;
    request.provider_session_id = command.session_id.clone();
    request.claude_session_id = command.session_id;
    request.env_remove = command.env_remove;
    for name in aidp_gateway_sessions::builtin_providers::inherited_foreign_env(
        providers,
        provider.as_ref(),
    ) {
        if !command.env.contains_key(&name) && !request.env_remove.contains(&name) {
            request.env_remove.push(name);
        }
    }
    request.env.extend(command.env);
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/owned_sessions_tests.rs"]
mod tests;
