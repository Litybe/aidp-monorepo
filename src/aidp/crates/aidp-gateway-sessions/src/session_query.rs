//! The read side of the session manager: lookup, listing, search, event paging and markdown export.

use super::*;
use aidp_agents::models::session_event_view::SessionEventView;

impl SessionManager {
    pub fn get(&self, id: &str) -> Option<SessionRecord> {
        self.snapshot(id)
    }

    /// Shallow update of `title`, `pinned`, `archived`, `unread`, `color`, `icon`; unknown keys are ignored.
    /// A null or empty `title` clears it; `None` means unknown id.
    pub fn patch(&self, id: &str, body: &Value) -> Option<SessionRecord> {
        let was_archived = self.snapshot(id).map(|record| record.archived);
        let rec = self.update(id, |r| {
            if let Some(v) = body.get("title") {
                r.title = v
                    .as_str()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
            }
            if let Some(b) = body.get("pinned").and_then(Value::as_bool) {
                r.pinned = b;
            }
            if let Some(b) = body.get("archived").and_then(Value::as_bool) {
                r.archived = b;
            }
            if let Some(b) = body.get("unread").and_then(Value::as_bool) {
                r.unread = b;
            }
            for (key, field) in [("color", &mut r.color), ("icon", &mut r.icon)] {
                if let Some(v) = body.get(key) {
                    *field = v
                        .as_str()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                }
            }
            r.clone()
        })?;
        if was_archived == Some(false) && rec.archived && self.scratch_is_unused(&rec) {
            let _ = self.release_session_workspace(&rec);
        }
        self.bus.emit(EVENT_UPDATED, Self::summary(&rec));
        Some(rec)
    }

    pub fn list(
        &self,
        status: Option<SessionStatus>,
        project_id: Option<&str>,
        limit: usize,
    ) -> Vec<SessionRecord> {
        self.search(status, project_id, None, limit)
    }

    /// Same filters as `list`, plus a free-text `q` over title/template/target/projectName.
    pub fn search(
        &self,
        status: Option<SessionStatus>,
        project_id: Option<&str>,
        q: Option<&str>,
        limit: usize,
    ) -> Vec<SessionRecord> {
        self.query(&SessionQuery {
            status,
            project_id: project_id.map(str::to_string),
            text: q.map(str::to_string),
            limit: Some(if limit == 0 {
                DEFAULT_SEARCH_LIMIT
            } else {
                limit
            }),
            ..SessionQuery::default()
        })
    }

    /// The sessions matching `query`, newest first. Queued and running sessions are answered
    /// from memory; every other read is one SQL statement with the filters pushed down, and a
    /// row that is still open is replaced by its fresher in-memory copy.
    pub fn query(&self, query: &SessionQuery) -> Vec<SessionRecord> {
        let open_only = matches!(
            query.status,
            Some(
                SessionStatus::Queued
                    | SessionStatus::Running
                    | SessionStatus::WaitingUser
                    | SessionStatus::Idle
            )
        ) && query.from.is_none()
            && query.to.is_none()
            && query.ticket.is_none()
            && query.tickets.is_none()
            && !query.with_ticket
            && query.open_ticket_since.is_none()
            && !query.by_activity;
        if open_only {
            let cached: Vec<Arc<SessionRecord>> = lock(&self.index)
                .values()
                .filter(|s| query.status.is_none_or(|st| s.status == st))
                .filter(|s| {
                    query
                        .project_id
                        .as_deref()
                        .is_none_or(|p| s.project_id == p)
                })
                .filter(|s| {
                    query
                        .origins
                        .as_ref()
                        .is_none_or(|kinds| kinds.contains(&s.origin.kind))
                })
                .filter(|s| query.text.as_deref().is_none_or(|n| matches_q(s, n)))
                .cloned()
                .collect();
            let mut found: Vec<SessionRecord> =
                cached.into_iter().map(Arc::unwrap_or_clone).collect();
            found.sort_by(|a, b| b.started_at.cmp(&a.started_at));
            found.truncate(query.limit.unwrap_or(usize::MAX));
            return found;
        }
        let mut found = crate::session_db::query(&self.database, query);
        let replacements: Vec<(usize, Arc<SessionRecord>)> = {
            let idx = lock(&self.index);
            found
                .iter()
                .enumerate()
                .filter_map(|(i, record)| idx.get(&record.id).cloned().map(|fresh| (i, fresh)))
                .collect()
        };
        for (i, fresh) in replacements {
            found[i] = Arc::unwrap_or_clone(fresh);
        }
        found
    }

    /// Every session with an agent process, newest first; see [`SessionStatus::is_live`].
    pub fn live(&self) -> Vec<SessionRecord> {
        let cached: Vec<Arc<SessionRecord>> = lock(&self.index)
            .values()
            .filter(|rec| rec.status.is_live())
            .cloned()
            .collect();
        let mut found: Vec<SessionRecord> = cached.into_iter().map(Arc::unwrap_or_clone).collect();
        found.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        found
    }

    /// A paged, re-readable view of the sessions matching `query`; see [`SessionManager::paged`].
    pub fn stream(&self, query: SessionQuery) -> crate::models::session_stream::SessionStream<'_> {
        crate::models::session_stream::SessionStream {
            manager: self,
            query,
        }
    }

    /// The sessions matching `query`, newest first, one database page at a time, each replaced
    /// by its fresher in-memory copy when it is still open.
    pub fn paged(&self, query: &SessionQuery) -> Box<dyn Iterator<Item = SessionRecord> + '_> {
        Box::new(
            crate::session_db::pages(self.database.clone(), query).map(|record| {
                let fresh = lock(&self.index).get(&record.id).cloned();
                match fresh {
                    Some(fresh) => Arc::unwrap_or_clone(fresh),
                    None => record,
                }
            }),
        )
    }

    /// The sessions of ticket `key` plus every session started in the last days, which is what
    /// the share of a rate-limit window needs.
    pub fn ticket_window_records(&self, key: &str) -> Vec<SessionRecord> {
        let mut records = self.query(&SessionQuery {
            ticket: Some(key.to_string()),
            ..SessionQuery::default()
        });
        let since = chrono::Utc::now() - chrono::Duration::days(WINDOW_LOOKBACK_DAYS);
        let recent = self.query(&SessionQuery {
            from: Some(aidp_util::time::iso_millis(since)),
            ..SessionQuery::default()
        });
        let mut known: std::collections::HashSet<String> =
            records.iter().map(|record| record.id.clone()).collect();
        records.extend(
            recent
                .into_iter()
                .filter(|record| known.insert(record.id.clone())),
        );
        records
    }

    /// How many sessions are stored, past ones included.
    pub fn total(&self) -> usize {
        crate::session_db::count(&self.database)
    }

    /// How many stored sessions are in `status`.
    pub fn count_status(&self, status: SessionStatus) -> usize {
        crate::session_db::count_status(&self.database, status)
    }

    pub fn running_count(&self) -> usize {
        lock(&self.live).len()
    }

    pub fn is_running(&self, id: &str) -> bool {
        lock(&self.live).contains_key(id)
    }

    /// Open sub-agents counted incrementally for a live session; survives `EventWindow` eviction.
    pub fn active_subagent_count(&self, id: &str) -> usize {
        let Some(live) = lock(&self.live).get(id).cloned() else {
            return 0;
        };
        let count = lock(&live.open_subagents).values().sum();
        count
    }

    /// The events of the running agent (since the last relaunch) while none was evicted; never touches the disk.
    pub fn live_events(&self, id: &str) -> Option<Vec<Value>> {
        let l = lock(&self.live).get(id).cloned()?;
        let window = lock(&l.events);
        window.is_whole().then(|| window.snapshot())
    }

    /// The events of a session: everything in memory while nothing was evicted, else the tail of
    /// the JSONL log (at most [`MAX_SCAN_BYTES`] of it). Readers that follow a session page
    /// through [`SessionManager::events_page`] instead.
    pub fn events(&self, id: &str) -> Vec<Value> {
        self.flush_events(id);
        if let Some(l) = lock(&self.live).get(id).cloned() {
            let window = lock(&l.events);
            if window.first_index() == 0 {
                return window.snapshot();
            }
        }
        let stored = || {
            crate::session_db::exists(&self.database, id)
                .map_err(|error| tracing::warn!(session_id = id, %error, "session not looked up"))
                .unwrap_or(false)
        };
        if lock(&self.index).contains_key(id) || stored() {
            read_jsonl(&self.events_file(id))
        } else {
            Vec::new()
        }
    }

    /// The next events after `cursor`, at most `limit`, and the cursor moved past them: from the
    /// in-memory window while the cursor is inside it, else from the JSONL log.
    pub fn events_page(&self, id: &str, cursor: &mut EventCursor, limit: usize) -> Vec<Value> {
        let live = lock(&self.live).get(id).cloned();
        if let Some(live) = &live {
            if let Some(events) = lock(&live.events).since(cursor.index, limit) {
                cursor.index += events.len();
                cursor.offset = None;
                return events;
            }
            lock(&live.log).flush();
        }
        let skip = if cursor.offset.is_some() {
            0
        } else {
            cursor.index
        };
        let page = read_jsonl_page::<Value>(&self.events_file(id), cursor.offset, skip, limit);
        match page.offset {
            Some(offset) => {
                cursor.index += page.lines;
                cursor.offset = Some(offset);
            }
            None => cursor.offset = None,
        }
        page.items
    }

    /// Markdown transcript for `GET /api/sessions/:id/export.md`. `None` for
    /// an unknown id; the caller turns that into a 404.
    pub fn export_markdown(&self, id: &str) -> Option<String> {
        let rec = self.get(id)?;
        let events = self.events(id);
        Some(render_markdown(&rec, &events))
    }
}

/// Case-insensitive `GET /api/sessions?q=` match on title, template, target and project name.
/// A blank needle matches everything.
pub(super) fn matches_q(rec: &SessionRecord, needle: &str) -> bool {
    let n = needle.trim().to_lowercase();
    if n.is_empty() {
        return true;
    }
    [
        rec.title.as_deref(),
        rec.template_id.as_deref(),
        rec.target.as_deref(),
        Some(rec.project_name.as_str()),
    ]
    .into_iter()
    .flatten()
    .any(|f| f.to_lowercase().contains(&n))
}

/// Render a session transcript as standalone Markdown: title, metadata, one section per event.
/// Never panics on a missing key.
pub fn render_markdown(rec: &SessionRecord, events: &[Value]) -> String {
    let mut out = String::new();
    let heading = rec
        .title
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("Session {}", rec.id));
    out.push_str(&format!("# {heading}\n\n"));

    out.push_str("## Metadata\n\n");
    out.push_str(&format!("- **Project**: {}\n", rec.project_name));
    out.push_str(&format!("- **Engine**: {}\n", rec.engine));
    if let Some(t) = &rec.template_id {
        out.push_str(&format!("- **Template**: {t}\n"));
    }
    if let Some(t) = &rec.target {
        out.push_str(&format!("- **Target**: {t}\n"));
    }
    out.push_str(&format!("- **Status**: {}\n", rec.status.as_str()));
    out.push_str(&format!("- **Started**: {}\n", rec.started_at));
    if let Some(e) = &rec.ended_at {
        out.push_str(&format!("- **Ended**: {e}\n"));
    }
    out.push_str(&format!("- **Turns**: {}\n\n", rec.turns));

    out.push_str("## Transcript\n\n");
    for ev in events {
        let view = SessionEventView(ev);
        match view.kind() {
            Some(SessionEventKind::Text) => {
                let text = view.text().unwrap_or_default();
                out.push_str(text);
                out.push_str("\n\n");
            }
            Some(SessionEventKind::Thinking) => {
                let text = view.text().unwrap_or_default();
                out.push_str("*Thinking:* ");
                out.push_str(text);
                out.push_str("\n\n");
            }
            Some(SessionEventKind::UserMessage) => {
                let text = view.text().unwrap_or_default();
                out.push_str("**User:** ");
                out.push_str(text);
                out.push_str("\n\n");
            }
            Some(SessionEventKind::ToolUse) => {
                let name = view.name().unwrap_or("tool");
                let input = view.input().cloned().unwrap_or(Value::Null);
                out.push_str(&format!(
                    "**Tool call: {name}**\n\n```json\n{}\n```\n\n",
                    serde_json::to_string_pretty(&input).unwrap_or_default()
                ));
            }
            Some(SessionEventKind::ToolResult) => {
                let content = ev
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let is_error = view.is_error();
                let label = if is_error {
                    "Tool result (error)"
                } else {
                    "Tool result"
                };
                out.push_str(&format!("**{label}:**\n\n```\n{content}\n```\n\n"));
            }
            Some(SessionEventKind::Raw) => {
                let raw = ev.get("raw").cloned().unwrap_or(Value::Null);
                out.push_str(&format!(
                    "**Raw event:**\n\n```json\n{}\n```\n\n",
                    serde_json::to_string_pretty(&raw).unwrap_or_default()
                ));
            }
            Some(SessionEventKind::System) => {
                let subtype = view.subtype().unwrap_or_default();
                out.push_str(&format!(
                    "**System ({subtype}):**\n\n```json\n{}\n```\n\n",
                    serde_json::to_string_pretty(ev).unwrap_or_default()
                ));
            }
            Some(SessionEventKind::TurnEnd) => {
                let result = view.result().unwrap_or_default();
                out.push_str("**Turn end:** ");
                out.push_str(if result.is_empty() {
                    NO_RESULT_TEXT
                } else {
                    result
                });
                out.push_str("\n\n");
            }
            Some(SessionEventKind::WorkflowProgress) => {
                let run_id = ev.get("runId").and_then(Value::as_str).unwrap_or("");
                let agent = ev.get("agent").and_then(Value::as_str).unwrap_or("");
                let status = ev.get("status").and_then(Value::as_str).unwrap_or("");
                let phase = ev.get("phase").and_then(Value::as_str).unwrap_or("");
                out.push_str(&format!(
                    "**Workflow progress ({run_id}):** {agent} [{phase}] — {status}\n\n"
                ));
            }
            Some(SessionEventKind::Question) => {
                let questions = ev.get("questions").cloned().unwrap_or(Value::Null);
                out.push_str(&format!(
                    "**Question:**\n\n```json\n{}\n```\n\n",
                    serde_json::to_string_pretty(&questions).unwrap_or_default()
                ));
            }
            Some(SessionEventKind::UserReply) => {
                let answers = ev.get("answers").cloned().unwrap_or(Value::Null);
                out.push_str(&format!(
                    "**User reply:**\n\n```json\n{}\n```\n\n",
                    serde_json::to_string_pretty(&answers).unwrap_or_default()
                ));
            }
            Some(SessionEventKind::Log) => {
                let text = view.text().unwrap_or_default();
                out.push_str(&format!("```\n{text}\n```\n\n"));
            }
            Some(SessionEventKind::Error) => {
                let message = ev
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                out.push_str(&format!("**Error:** {message}\n\n"));
            }
            Some(SessionEventKind::Model | SessionEventKind::Image) | None => {
                out.push_str(&format!(
                    "**Unknown event ({}):**\n\n```json\n{}\n```\n\n",
                    view.kind_label(),
                    serde_json::to_string_pretty(ev).unwrap_or_default()
                ));
            }
        }
    }
    out
}
