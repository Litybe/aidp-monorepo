//! Daemon session and worktree payloads used by the Sessions page.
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
#[serde(default)]
pub struct Worktree {
    pub key: String,
    pub project: String,
    pub path: String,
    pub branch: String,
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
}
