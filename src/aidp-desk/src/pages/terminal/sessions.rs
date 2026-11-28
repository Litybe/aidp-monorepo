//! Session sources of the left panel (daemon sessions, Claude transcripts, worktrees) merged into rows.
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DSession {
    pub id: String,
    pub title: String,
    pub status: String,
    pub cwd: String,
    pub model: String,
    pub provider_session_id: Option<String>,
    pub claude_session_id: Option<String>,
    pub started_at: String,
    pub template_id: String,
    pub pending_question: Option<Value>,
    #[serde(alias = "issueKey")]
    pub ticket_key: Option<String>,
}

impl DSession {
    /// The provider session id: the neutral key, else an older daemon's `claudeSessionId`.
    pub fn resume_id(&self) -> Option<&str> {
        self.provider_session_id
            .as_deref()
            .or(self.claude_session_id.as_deref())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Transcript {
    pub id: String,
    pub first_prompt: String,
    pub modified: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Worktree {
    pub key: String,
    pub project: String,
    pub path: String,
    pub branch: String,
}

/// A running daemon session owns its transcript (headless, stdin held by the daemon).
pub fn resume_allowed(status: &str) -> bool {
    status != "running"
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub title: String,
    pub sub: String,
    pub status: String,
    pub cwd: String,
    pub claude_id: Option<String>,
    /// Driven by the daemon: no terminal resume, offer the ticket instead.
    pub driven: bool,
    pub ticket: Option<String>,
    pub when: String,
}

fn has(hay: &str, q: &str) -> bool {
    hay.to_lowercase().contains(q)
}

/// Daemon rows win over transcripts with the same id. `cwd` is the project path used for transcripts.
pub fn merge(
    daemon: &[DSession],
    local: &[Transcript],
    cwd: &str,
    q: &str,
    status: &str,
) -> Vec<Row> {
    let q = q.trim().to_lowercase();
    let mut rows: Vec<Row> = daemon
        .iter()
        .filter(|s| status.is_empty() || s.status == status)
        .map(|s| Row {
            title: if s.title.is_empty() {
                s.id.clone()
            } else {
                s.title.clone()
            },
            sub: [s.model.as_str(), s.template_id.as_str(), s.cwd.as_str()]
                .into_iter()
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
            status: s.status.clone(),
            cwd: s.cwd.strip_prefix("\\\\?\\").unwrap_or(&s.cwd).to_string(),
            claude_id: s.resume_id().map(str::to_owned),
            driven: !resume_allowed(&s.status),
            ticket: s.ticket_key.clone(),
            when: s.started_at.clone(),
        })
        .collect();
    if status.is_empty() {
        let known = |id: &str| daemon.iter().any(|s| s.resume_id() == Some(id));
        rows.extend(local.iter().filter(|t| !known(&t.id)).map(|t| Row {
            title: if t.first_prompt.is_empty() {
                t.id.clone()
            } else {
                t.first_prompt.clone()
            },
            sub: t.id.clone(),
            status: String::new(),
            cwd: cwd.to_string(),
            claude_id: Some(t.id.clone()),
            driven: false,
            ticket: None,
            when: t.modified.clone(),
        }));
    }
    rows.retain(|r| q.is_empty() || has(&r.title, &q) || has(&r.sub, &q) || has(&r.cwd, &q));
    rows.sort_by(|a, b| b.when.cmp(&a.when));
    rows
}

pub fn filter_worktrees<'a>(
    w: &'a [Worktree],
    project: Option<&str>,
    q: &str,
) -> Vec<&'a Worktree> {
    let q = q.trim().to_lowercase();
    w.iter()
        .filter(|w| project.is_none_or(|p| w.project == p))
        .filter(|w| q.is_empty() || has(&w.key, &q) || has(&w.branch, &q) || has(&w.path, &q))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_id_prefers_the_neutral_key_then_the_legacy_one() {
        let both: DSession =
            serde_json::from_str(r#"{"providerSessionId":"p","claudeSessionId":"c"}"#).unwrap();
        let old: DSession = serde_json::from_str(r#"{"claudeSessionId":"c"}"#).unwrap();
        assert_eq!(both.resume_id(), Some("p"));
        assert_eq!(old.resume_id(), Some("c"));
    }

    fn d(id: &str, status: &str, cid: Option<&str>, at: &str) -> DSession {
        DSession {
            id: id.into(),
            title: format!("t-{id}"),
            status: status.into(),
            claude_session_id: cid.map(Into::into),
            started_at: at.into(),
            ..Default::default()
        }
    }
    fn t(id: &str, at: &str) -> Transcript {
        Transcript {
            id: id.into(),
            first_prompt: "hello".into(),
            modified: at.into(),
        }
    }

    #[test]
    fn resume_rule() {
        assert!(!resume_allowed("running"));
        assert!(resume_allowed("done") && resume_allowed("failed") && resume_allowed(""));
    }

    #[test]
    fn merge_dedupes_and_sorts() {
        let ds = [
            d("a", "running", Some("c1"), "2026-01-02"),
            d("b", "done", Some("c2"), "2026-01-01"),
        ];
        let ts = [t("c1", "x"), t("c2", "y"), t("c3", "2026-01-03")];
        let rows = merge(&ds, &ts, "/p", "", "");
        let titles: Vec<_> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["hello", "t-a", "t-b"]);
        assert!(!rows[0].driven && rows[1].driven && !rows[2].driven);
        assert_eq!(rows[0].cwd, "/p");
    }

    #[test]
    fn merge_filters() {
        let ds = [d("a", "running", None, "1"), d("b", "done", None, "2")];
        assert_eq!(merge(&ds, &[t("z", "3")], "/p", "", "done").len(), 1);
        assert_eq!(merge(&ds, &[], "/p", "T-A", "").len(), 1);
        assert!(merge(&ds, &[], "/p", "zzz", "").is_empty());
    }

    #[test]
    fn worktree_filter() {
        let w = [
            Worktree {
                key: "GH-1".into(),
                project: "p1".into(),
                branch: "feat/x".into(),
                ..Default::default()
            },
            Worktree {
                key: "GH-2".into(),
                project: "p2".into(),
                ..Default::default()
            },
        ];
        assert_eq!(filter_worktrees(&w, Some("p1"), "").len(), 1);
        assert_eq!(filter_worktrees(&w, None, "feat").len(), 1);
        assert_eq!(filter_worktrees(&w, None, "").len(), 2);
    }
}
