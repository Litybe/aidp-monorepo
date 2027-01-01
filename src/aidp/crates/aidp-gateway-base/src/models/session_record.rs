use crate::models::constants::engine::ENGINE_PROMPT;
use crate::models::enums::{
    origin_kind::OriginKind, session_kind::SessionKind, session_status::SessionStatus,
};
use crate::models::{
    context_usage::ContextUsage, origin::Origin, pending_question::PendingQuestion,
    token_totals::TokenTotals, workspace::Workspace,
};
use aidp_agents::AgentTask;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_config_id: Option<String>,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_session_id: Option<String>,
    pub project_id: String,
    pub project_name: String,
    pub cwd: String,
    pub engine: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub prompt: String,
    pub permission_mode: String,
    /// The permission mode the agent reported when it started; it can differ from `permission_mode`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_permission_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_budget_usd: Option<f64>,
    pub status: SessionStatus,
    pub started_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    /// When the user or the agent last said something; the end of the process does not move it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_activity_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Legacy mirror of `providerSessionId`, still serialized for older clients and read from old rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claude_session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumed_from: Option<String>,
    /// The daemon relaunched this session after a restart; it is never relaunched twice.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resumed: bool,
    /// The CLI's cost *estimate* — informational on a subscription.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    /// `costUsd` when the daemon last relaunched the session: the CLI reports its cost per process.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_base_usd: Option<f64>,
    #[serde(default)]
    pub turns: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_question: Option<PendingQuestion>,
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation_run_id: Option<String>,
    /// Run id of the `aidp run start` envelope seen on the session stream; first one wins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_run_id: Option<String>,
    #[serde(default)]
    pub event_count: u64,
    #[serde(default)]
    pub auto_close: bool,
    /// Cumulative tokens — what actually counts against a Max subscription.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenTotals>,
    /// User-editable label shown in the viewer sidebar (Lot 1a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub unread: bool,
    /// Accent colour the user gave the session in the Studio sidebar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Icon the user gave the session in the Studio sidebar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Git HEAD of the session cwd at start; the base `GET /api/sessions/:id/changes` diffs against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_sha: Option<String>,
    /// Gateway session id whose vault-run artefacts were folded into this
    /// session's prompt (Lot 6a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_from: Option<String>,
    /// Depth of this session in a `contextFrom` chain. `None` for an
    /// unchained launch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_depth: Option<u32>,
    /// Where the session runs: the project checkout or a ticket worktree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<Workspace>,
    /// Non-fatal notes about how the launch was resolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// The session was launched headless; a resume of it stays headless.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub headless: bool,
    /// Context fill of the latest assistant message, plus compactions seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<ContextUsage>,
    /// The agent's own task list, bounded to the last `MAX_AGENT_TASKS` items.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<AgentTask>,
}

impl SessionRecord {
    /// The provider's own session id, from the neutral key or an old row's legacy key.
    pub fn session_id_for_resume(&self) -> Option<String> {
        self.provider_session_id
            .clone()
            .or_else(|| self.claude_session_id.clone())
    }

    /// What names the session on screen: its title, first prompt, target or template, the first that
    /// is not blank; a caller with none falls back to an id.
    pub fn display_title<'a>(&'a self, first_prompt: Option<&'a str>) -> Option<&'a str> {
        [
            self.title.as_deref(),
            first_prompt,
            self.target.as_deref(),
            self.template_id.as_deref(),
        ]
        .into_iter()
        .flatten()
        .find(|name| !name.trim().is_empty())
    }

    /// The instant the session lists sort and group by; same rule as the `activity_at` column.
    pub fn activity_at(&self) -> &str {
        self.last_activity_at
            .as_deref()
            .or(self.ended_at.as_deref())
            .unwrap_or(&self.started_at)
    }

    /// Rewrites `cwd` and the workspace path in their plain form, never `\\?\...`.
    pub fn use_plain_paths(&mut self) {
        self.cwd = aidp_util::paths::plain_path_str(&self.cwd);
        if let Some(workspace) = self.workspace.as_mut() {
            workspace.path = aidp_util::paths::plain_path(&workspace.path);
        }
    }

    /// True for an interactive prompt session of the viewer that no run, flow, automation or one-shot owns.
    pub fn is_free_standing(&self) -> bool {
        self.kind().is_some()
            && self.automation_id.is_none()
            && self.automation_run_id.is_none()
            && self.workflow_run_id.is_none()
            && !self.auto_close
            && !self.headless
    }

    /// True for a session a run, a flow or a pull request fix started on its own.
    pub fn is_automatic(&self) -> bool {
        [OriginKind::Run, OriginKind::Flow, OriginKind::PrFix]
            .into_iter()
            .any(|kind| self.origin.is(kind))
    }

    /// True when the session has a budget cap and has spent all of it.
    pub fn budget_spent(&self) -> bool {
        self.max_budget_usd
            .is_some_and(|max| self.cost_usd.unwrap_or(0.0) >= max)
    }

    /// True when a restart requeued a session that already ran: only then does a queued record carry real work.
    pub fn has_run(&self) -> bool {
        self.resumed
    }

    /// `Free` for a prompt session started from the viewer, `None` otherwise.
    pub fn kind(&self) -> Option<SessionKind> {
        (self.engine == ENGINE_PROMPT && self.origin.is(OriginKind::Ui))
            .then_some(SessionKind::Free)
    }
}
