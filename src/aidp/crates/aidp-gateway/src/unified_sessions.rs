//! The merged session list served by `GET /api/sessions/unified`: transcripts on disk and daemon chats.

use crate::models::constants::unified_sessions::{ARCHIVE_IDLE_DAYS, ORIGIN_EXTERNAL};
use crate::models::UnifiedSession;
use aidp_agents::config::LEGACY_PROVIDER;
use aidp_agents::ExternalSessionSummary;
use aidp_core::vault::{checked_out_branch, is_linked_worktree};
use aidp_gateway_base::models::enums::origin_kind::OriginKind;
use aidp_gateway_base::models::session_record::SessionRecord;
use std::collections::{HashMap, HashSet};
use std::path::Path;

fn from_file(provider: String, file: ExternalSessionSummary) -> UnifiedSession {
    UnifiedSession {
        id: file.id,
        provider,
        origin: ORIGIN_EXTERNAL.to_string(),
        cwd: aidp_util::paths::plain_path_str(&file.cwd),
        git_branch: file.git_branch,
        first_prompt: file.first_prompt,
        started: file.started,
        modified: file.modified,
        entrypoint: file.entrypoint,
        cost_usd: file.cost_usd,
        model: file.model,
        daemon_id: None,
        session: None,
    }
}

/// The daemon origin kinds a list request shows: those of the comma-separated `origin`, else the studio chats.
pub fn daemon_origins(origin: Option<&str>) -> Vec<String> {
    origin
        .unwrap_or(OriginKind::StudioChat.as_str())
        .split(',')
        .map(|kind| kind.trim().to_string())
        .collect()
}

/// `origins` split into the workflow kinds and the others: each side has its own share of the list.
pub fn split_workflows(origins: Vec<String>) -> (Vec<String>, Vec<String>) {
    origins.into_iter().partition(|kind| {
        matches!(
            kind.parse(),
            Ok(OriginKind::Run | OriginKind::Flow | OriginKind::PrFix)
        )
    })
}

/// The instant before which a session nothing else tells about counts as old.
pub fn idle_limit(now: chrono::DateTime<chrono::Utc>) -> String {
    aidp_util::time::iso_millis(now - chrono::Duration::days(ARCHIVE_IDLE_DAYS))
}

/// Lists an ended, unpinned chat as archived when its CLI archived it (`archived`, by CLI session id);
/// one the CLI knows nothing about follows its age. The stored record is not changed.
pub fn follow_cli_archives(
    records: &mut [SessionRecord],
    archived: &HashMap<String, bool>,
    now: chrono::DateTime<chrono::Utc>,
) {
    let limit = idle_limit(now);
    for record in records {
        if !record.origin.is(OriginKind::StudioChat) || record.pinned || !record.status.is_final() {
            continue;
        }
        let known = record
            .session_id_for_resume()
            .and_then(|id| archived.get(&id).copied());
        record.archived |= known.unwrap_or_else(|| record.activity_at() < limit.as_str());
    }
}

/// The branch of a session: the one checked out now while it is live, else the one recorded at launch.
/// An old record without one reads its own linked worktree, never a shared checkout that has moved on.
fn branch_of(record: &SessionRecord) -> Option<String> {
    let recorded = record.workspace.as_ref().and_then(|w| w.branch.clone());
    let cwd = Path::new(&record.cwd);
    if record.status.is_live() {
        return checked_out_branch(cwd).or(recorded);
    }
    recorded.or_else(|| {
        is_linked_worktree(cwd)
            .then(|| checked_out_branch(cwd))
            .flatten()
    })
}

fn from_record(mut record: SessionRecord) -> UnifiedSession {
    record.use_plain_paths();
    let branch = branch_of(&record);
    if let Some(workspace) = record.workspace.as_mut() {
        workspace.branch.clone_from(&branch);
    }
    UnifiedSession {
        id: record
            .session_id_for_resume()
            .unwrap_or_else(|| record.id.clone()),
        provider: record
            .provider
            .clone()
            .unwrap_or_else(|| LEGACY_PROVIDER.to_string()),
        origin: record.origin.kind.clone(),
        cwd: record.cwd.clone(),
        git_branch: branch,
        first_prompt: record
            .title
            .clone()
            .or_else(|| record.last_text.clone())
            .unwrap_or_default(),
        started: Some(record.started_at.clone()),
        modified: record.activity_at().to_string(),
        entrypoint: record.origin.kind.clone(),
        cost_usd: record.cost_usd,
        model: record.model.clone(),
        daemon_id: Some(record.id.clone()),
        session: Some(record),
    }
}

/// Merges the provider transcripts with the daemon sessions, newest `modified` first.
/// Without `origin`: transcripts plus the `studio-chat` sessions that have a provider id and a folder and
/// are not already a transcript. `origin=external`: transcripts only. Any other `origin`: the daemon
/// sessions of these comma-separated kinds, unfiltered.
pub fn merge(
    files: Vec<(String, ExternalSessionSummary)>,
    records: Vec<SessionRecord>,
    origin: Option<&str>,
) -> Vec<UnifiedSession> {
    let mut merged: Vec<UnifiedSession> = Vec::new();
    if origin.is_none_or(|kind| kind == ORIGIN_EXTERNAL) {
        merged.extend(
            files
                .into_iter()
                .map(|(provider, file)| from_file(provider, file)),
        );
    }
    if origin != Some(ORIGIN_EXTERNAL) {
        let kinds = daemon_origins(origin);
        let known: HashSet<String> = merged.iter().map(|session| session.id.clone()).collect();
        let mut seen = HashSet::new();
        for record in records
            .into_iter()
            .filter(|record| kinds.contains(&record.origin.kind))
        {
            let entry = from_record(record);
            let joinable = entry.daemon_id.as_deref() != Some(entry.id.as_str())
                && !entry.cwd.is_empty()
                && !known.contains(&entry.id);
            if (origin.is_some() || joinable) && seen.insert(entry.id.clone()) {
                merged.push(entry);
            }
        }
    }
    merged.sort_by(|a, b| b.modified.cmp(&a.modified));
    merged
}

#[cfg(test)]
#[path = "../tests/unit/unified_sessions_tests.rs"]
mod tests;
