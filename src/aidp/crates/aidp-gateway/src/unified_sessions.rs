//! The merged session list served by `GET /api/sessions/unified`: transcripts on disk and daemon chats.

use crate::models::constants::unified_sessions::{DEFAULT_PROVIDER, ORIGIN_EXTERNAL, STUDIO_CHAT};
use crate::models::{SessionRecord, UnifiedSession};
use aidp_agents::ExternalSessionSummary;
use std::collections::HashSet;

fn from_file(provider: String, file: ExternalSessionSummary) -> UnifiedSession {
    UnifiedSession {
        id: file.id,
        provider,
        origin: ORIGIN_EXTERNAL.to_string(),
        cwd: aidp_state::plain_path_str(&file.cwd),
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

fn from_record(mut record: SessionRecord) -> UnifiedSession {
    record.use_plain_paths();
    UnifiedSession {
        id: record
            .session_id_for_resume()
            .unwrap_or_else(|| record.id.clone()),
        provider: record
            .provider
            .clone()
            .unwrap_or_else(|| DEFAULT_PROVIDER.to_string()),
        origin: record.origin.kind.clone(),
        cwd: record.cwd.clone(),
        git_branch: None,
        first_prompt: record
            .title
            .clone()
            .or_else(|| record.last_text.clone())
            .unwrap_or_default(),
        started: Some(record.started_at.clone()),
        modified: record
            .ended_at
            .clone()
            .unwrap_or_else(|| record.started_at.clone()),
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
/// sessions of that kind, unfiltered.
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
        let kind = origin.unwrap_or(STUDIO_CHAT);
        let known: HashSet<String> = merged.iter().map(|session| session.id.clone()).collect();
        let mut seen = HashSet::new();
        for record in records
            .into_iter()
            .filter(|record| record.origin.kind == kind)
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
