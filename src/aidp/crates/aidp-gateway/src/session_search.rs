//! Bounded full-text search across unified session transcripts (`GET /api/sessions/search`).

use crate::models::constants::session_search::{
    DEFAULT_LIMIT, EXCERPT_LEAD_CHARS, MAX_EVENTS_PER_SESSION, MAX_EXCERPT_CHARS,
    MAX_HITS_PER_SESSION, MAX_LIMIT, MAX_QUERY_CHARS, MAX_SCAN_MS, MAX_SCAN_SESSIONS,
    MAX_TEXT_BYTES_PER_SESSION, STATUS_DONE,
};
use crate::models::enums::SessionEventKind;
use crate::models::UnifiedSession;
use crate::projects::Project;
use aidp_api_types::{
    SessionSearchFacet, SessionSearchFacets, SessionSearchGroup, SessionSearchHit,
    SessionSearchResponse, SessionSearchRole,
};
use chrono::{DateTime, Duration, Utc};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

/// Parsed query parameters for `GET /api/sessions/search`.
#[derive(Debug, Clone, Default)]
pub struct SearchParams {
    pub query: String,
    pub providers: Vec<String>,
    pub projects: Vec<String>,
    pub days: Option<u32>,
    pub roles: Vec<SessionSearchRole>,
    pub limit: usize,
    pub offset: usize,
}

impl SearchParams {
    /// Normalizes limits and splits comma-separated filter lists.
    pub fn normalized(mut self) -> Self {
        if self.limit == 0 {
            self.limit = DEFAULT_LIMIT;
        } else if self.limit > MAX_LIMIT {
            self.limit = MAX_LIMIT;
        }
        if self.query.chars().count() > MAX_QUERY_CHARS {
            self.query = self.query.chars().take(MAX_QUERY_CHARS).collect();
        }
        self.providers = split_csv(&self.providers);
        self.projects = split_csv(&self.projects);
        self
    }
}

fn split_csv(values: &[String]) -> Vec<String> {
    values
        .iter()
        .flat_map(|v| v.split(','))
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Parses a comma-separated role filter (`user`, `assistant`, `tool`).
pub fn parse_roles(raw: Option<&str>) -> Vec<SessionSearchRole> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    raw.split(',')
        .filter_map(|part| match part.trim().to_lowercase().as_str() {
            "user" | "vous" => Some(SessionSearchRole::User),
            "assistant" | "agent" => Some(SessionSearchRole::Assistant),
            "tool" | "outil" => Some(SessionSearchRole::Tool),
            _ => None,
        })
        .collect()
}

/// Resolves `(project_id, project_name)` for a session `cwd` against registered projects.
pub fn resolve_project(cwd: &str, projects: &[Project]) -> (Option<String>, Option<String>) {
    let norm_cwd = cwd.replace('\\', "/").to_lowercase();
    let mut best: Option<(&Project, usize)> = None;
    for project in projects {
        let root = project.path.replace('\\', "/").to_lowercase();
        let root = root.trim_end_matches('/');
        if root.is_empty() {
            continue;
        }
        let matches = norm_cwd == root
            || norm_cwd
                .strip_prefix(root)
                .is_some_and(|rest| rest.starts_with('/'));
        if matches && best.is_none_or(|(_, len)| root.len() > len) {
            best = Some((project, root.len()));
        }
    }
    match best {
        Some((project, _)) => (Some(project.id.clone()), Some(project.name.clone())),
        None => (None, None),
    }
}

/// Extracts `(role, text, timestamp_ms)` from a neutral session event JSON object.
pub fn extract_event_entry(event: &Value) -> Option<(SessionSearchRole, String, Option<i64>)> {
    let kind: SessionEventKind = serde_json::from_value(event["kind"].clone()).ok()?;
    let ts = event["ts"].as_i64();
    match kind {
        SessionEventKind::UserMessage => {
            let text = event["text"]
                .as_str()
                .or_else(|| event["message"].as_str())?;
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some((SessionSearchRole::User, trimmed.to_string(), ts))
            }
        }
        SessionEventKind::UserReply => {
            let answers = event.get("answers").filter(|answers| !answers.is_null())?;
            Some((SessionSearchRole::User, answers.to_string(), ts))
        }
        SessionEventKind::Text | SessionEventKind::Thinking => {
            let text = event["text"].as_str()?;
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some((SessionSearchRole::Assistant, trimmed.to_string(), ts))
            }
        }
        SessionEventKind::Question => {
            let text = serde_json::to_string(&event["questions"]).ok()?;
            Some((SessionSearchRole::Assistant, text, ts))
        }
        SessionEventKind::ToolUse => {
            let name = event["name"].as_str().unwrap_or("tool");
            let input = &event["input"];
            let detail = match input {
                Value::Null => String::new(),
                Value::String(s) => s.clone(),
                other => serde_json::to_string(other).unwrap_or_default(),
            };
            let combined = if detail.is_empty() {
                name.to_string()
            } else {
                format!("{name} {detail}")
            };
            Some((SessionSearchRole::Tool, combined, ts))
        }
        SessionEventKind::ToolResult => {
            let text = event["content"]
                .as_str()
                .or_else(|| event["output"].as_str())?;
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some((SessionSearchRole::Tool, trimmed.to_string(), ts))
            }
        }
        SessionEventKind::WorkflowProgress
        | SessionEventKind::System
        | SessionEventKind::TurnEnd
        | SessionEventKind::Raw
        | SessionEventKind::Log
        | SessionEventKind::Error => None,
    }
}

/// Builds a compact single-line excerpt centered around the first matching query term.
pub fn build_excerpt(text: &str, terms: &[String]) -> String {
    let collapsed: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = collapsed.to_lowercase();
    let first_byte = terms
        .iter()
        .filter_map(|t| lower.find(t.as_str()))
        .min()
        .unwrap_or(0);
    let char_pos = lower[..first_byte].chars().count();
    let total_chars = collapsed.chars().count();
    if total_chars <= MAX_EXCERPT_CHARS {
        return collapsed;
    }
    let start_char = char_pos.saturating_sub(EXCERPT_LEAD_CHARS);
    let end_char = (start_char + MAX_EXCERPT_CHARS).min(total_chars);
    let start_char = if end_char == total_chars {
        total_chars.saturating_sub(MAX_EXCERPT_CHARS)
    } else {
        start_char
    };
    let slice: String = collapsed
        .chars()
        .skip(start_char)
        .take(end_char - start_char)
        .collect();
    let mut out = String::new();
    if start_char > 0 {
        out.push('…');
    }
    out.push_str(slice.trim());
    if end_char < total_chars {
        out.push('…');
    }
    out
}

fn matches_all_terms(text: &str, terms: &[String]) -> bool {
    if terms.is_empty() {
        return false;
    }
    let lower = text.to_lowercase();
    terms.iter().all(|term| lower.contains(term.as_str()))
}

fn within_days(modified: &str, days: Option<u32>, now: DateTime<Utc>) -> bool {
    let Some(days) = days else {
        return true;
    };
    let Ok(parsed) = DateTime::parse_from_rfc3339(modified) else {
        return false;
    };
    Duration::try_days(i64::from(days))
        .and_then(|span| now.checked_sub_signed(span))
        .is_none_or(|cutoff| parsed.with_timezone(&Utc) >= cutoff)
}

fn role_key(role: SessionSearchRole) -> &'static str {
    match role {
        SessionSearchRole::User => "user",
        SessionSearchRole::Assistant => "assistant",
        SessionSearchRole::Tool => "tool",
    }
}

fn role_label(role: SessionSearchRole) -> &'static str {
    match role {
        SessionSearchRole::User => "Messages utilisateur",
        SessionSearchRole::Assistant => "Réponses agent",
        SessionSearchRole::Tool => "Sorties d'outils",
    }
}

/// Executes a bounded full-text search using a caller-supplied event loader for each session.
pub fn execute_search<F>(
    sessions: &[UnifiedSession],
    projects: &[Project],
    params: SearchParams,
    now: DateTime<Utc>,
    mut load_events: F,
) -> SessionSearchResponse
where
    F: FnMut(&UnifiedSession) -> Vec<Value>,
{
    let params = params.normalized();
    let terms: Vec<String> = params
        .query
        .split_whitespace()
        .map(|s| s.to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let mut provider_counts: BTreeMap<String, u32> = BTreeMap::new();
    let mut project_counts: BTreeMap<String, (String, u32)> = BTreeMap::new();
    let mut role_counts: HashMap<SessionSearchRole, u32> = HashMap::new();

    let mut matched_groups: Vec<SessionSearchGroup> = Vec::new();
    let mut scanned_sessions: u32 = 0;
    let mut truncated = false;
    let start = Instant::now();

    let project_names: HashMap<&str, &str> = projects
        .iter()
        .map(|p| (p.id.as_str(), p.name.as_str()))
        .collect();

    for session in sessions {
        if !within_days(&session.modified, params.days, now) {
            continue;
        }
        let (resolved_pid, resolved_pname) = resolve_project(&session.cwd, projects);
        let pid = session
            .session
            .as_ref()
            .map(|s| s.project_id.clone())
            .filter(|id| !id.is_empty())
            .or(resolved_pid);
        let pname = pid
            .as_deref()
            .and_then(|id| project_names.get(id).map(|n| (*n).to_string()))
            .or(resolved_pname);

        if !params.providers.is_empty()
            && !params
                .providers
                .iter()
                .any(|p| p == &session.provider.to_lowercase())
        {
            continue;
        }
        if !params.projects.is_empty() {
            let pid_lower = pid.as_deref().unwrap_or_default().to_lowercase();
            let pname_lower = pname.as_deref().unwrap_or_default().to_lowercase();
            if !params
                .projects
                .iter()
                .any(|p| p == &pid_lower || p == &pname_lower)
            {
                continue;
            }
        }

        if terms.is_empty() {
            *provider_counts.entry(session.provider.clone()).or_insert(0) += 1;
            if let (Some(id), Some(name)) = (pid.as_ref(), pname.as_ref()) {
                let entry = project_counts
                    .entry(id.clone())
                    .or_insert_with(|| (name.clone(), 0));
                entry.1 += 1;
            }
            continue;
        }

        if scanned_sessions as usize >= MAX_SCAN_SESSIONS
            || start.elapsed().as_millis() >= u128::from(MAX_SCAN_MS)
        {
            truncated = true;
            break;
        }
        scanned_sessions += 1;

        let events = load_events(session);
        let mut hits: Vec<SessionSearchHit> = Vec::new();
        let mut hit_count: u32 = 0;
        let mut message_count: u32 = 0;
        let mut text_bytes: usize = 0;

        for (idx, event) in events.iter().take(MAX_EVENTS_PER_SESSION).enumerate() {
            if idx % 128 == 0 && start.elapsed().as_millis() >= u128::from(MAX_SCAN_MS) {
                truncated = true;
                break;
            }
            let Some((role, text, ts)) = extract_event_entry(event) else {
                continue;
            };
            text_bytes = text_bytes.saturating_add(text.len());
            if text_bytes > MAX_TEXT_BYTES_PER_SESSION {
                truncated = true;
                break;
            }
            message_count += 1;
            if !matches_all_terms(&text, &terms) {
                continue;
            }
            *role_counts.entry(role).or_insert(0) += 1;
            if !params.roles.is_empty() && !params.roles.contains(&role) {
                continue;
            }
            hit_count += 1;
            if hits.len() < MAX_HITS_PER_SESSION {
                hits.push(SessionSearchHit {
                    role,
                    excerpt: build_excerpt(&text, &terms),
                    timestamp_ms: ts,
                });
            }
        }

        if hit_count == 0 && matches_all_terms(&session.first_prompt, &terms) {
            let role = SessionSearchRole::User;
            *role_counts.entry(role).or_insert(0) += 1;
            if params.roles.is_empty() || params.roles.contains(&role) {
                hit_count = 1;
                hits.push(SessionSearchHit {
                    role,
                    excerpt: build_excerpt(&session.first_prompt, &terms),
                    timestamp_ms: None,
                });
            }
        }

        if hit_count == 0 {
            continue;
        }

        *provider_counts.entry(session.provider.clone()).or_insert(0) += hit_count;
        if let (Some(id), Some(name)) = (pid.as_ref(), pname.as_ref()) {
            let entry = project_counts
                .entry(id.clone())
                .or_insert_with(|| (name.clone(), 0));
            entry.1 += hit_count;
        }

        let title = session
            .session
            .as_ref()
            .and_then(|s| s.title.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| {
                if session.first_prompt.trim().is_empty() {
                    session.id.clone()
                } else {
                    session.first_prompt.clone()
                }
            });
        let status = session
            .session
            .as_ref()
            .map(|s| s.status.as_str().to_string())
            .unwrap_or_else(|| STATUS_DONE.to_string());

        matched_groups.push(SessionSearchGroup {
            session_id: session.id.clone(),
            daemon_id: session.daemon_id.clone(),
            origin: session.origin.clone(),
            title,
            status,
            provider: session.provider.clone(),
            model: session.model.clone(),
            project_id: pid,
            project_name: pname,
            cwd: session.cwd.clone(),
            modified: session.modified.clone(),
            message_count,
            hit_count,
            hits,
        });
    }

    let total_hits: u32 = matched_groups.iter().map(|g| g.hit_count).sum();
    let total_sessions = matched_groups.len() as u32;
    let end = params.offset.saturating_add(params.limit);
    let next_offset = (end < matched_groups.len()).then_some(end as u32);
    let groups = matched_groups
        .into_iter()
        .skip(params.offset)
        .take(params.limit)
        .collect();

    let facets = SessionSearchFacets {
        providers: provider_counts
            .into_iter()
            .map(|(key, count)| SessionSearchFacet {
                label: key.clone(),
                key,
                count,
            })
            .collect(),
        projects: project_counts
            .into_iter()
            .map(|(key, (label, count))| SessionSearchFacet { key, label, count })
            .collect(),
        roles: [
            SessionSearchRole::User,
            SessionSearchRole::Assistant,
            SessionSearchRole::Tool,
        ]
        .into_iter()
        .map(|r| SessionSearchFacet {
            key: role_key(r).to_string(),
            label: role_label(r).to_string(),
            count: *role_counts.get(&r).unwrap_or(&0),
        })
        .collect(),
    };

    SessionSearchResponse {
        query: params.query,
        total_hits,
        total_sessions,
        scanned_sessions,
        truncated,
        next_offset,
        groups,
        facets,
    }
}

#[cfg(test)]
#[path = "../tests/unit/session_search_tests.rs"]
mod tests;
