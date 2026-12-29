use super::launch_file::LaunchFile;
use super::{Attachment, Origin, WorkspaceRequest};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StartRequest {
    #[serde(default)]
    pub project_id: String,
    /// v7 | v4 | prompt (default: v7 when a template is given, else prompt)
    pub engine: Option<String>,
    pub template_id: Option<String>,
    pub target: Option<String>,
    pub inputs: Option<BTreeMap<String, String>>,
    /// Raw prompt (engine `prompt`), or extra instructions appended for v7/v4.
    pub prompt: Option<String>,
    /// Message sent once a relaunched session is back; set by the gateway, dropped from a client body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_up: Option<String>,
    /// Images sent with the first message.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    /// Other files of the first message: saved as session uploads, their paths added to `prompt`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<LaunchFile>,
    pub permission_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict_mcp_config: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_config_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_servers: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub denied_shell_commands: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub denied_mcp_tools: BTreeMap<String, Vec<String>>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Agent provider id overriding every other provider choice for this launch.
    #[serde(default)]
    pub provider: Option<String>,
    /// Role the routing matrix sees when `provider` is `auto`; set by the gateway, dropped from a client body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_role: Option<String>,
    /// Stage the routing matrix sees when `provider` is `auto`; set by the gateway, dropped from a client body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_stage: Option<String>,
    pub max_budget_usd: Option<f64>,
    pub origin: Option<Origin>,
    pub automation_id: Option<String>,
    pub automation_run_id: Option<String>,
    /// Gateway session id to resume (resumes the agent session stored on it).
    pub resume_from: Option<String>,
    /// When true with `resume_from`, forks into a new provider session id (`--fork-session`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fork_session: bool,
    /// End the process after the first completed turn with no pending question. Default: origin != "ui".
    pub auto_close: Option<bool>,
    /// Dispatch priority of a queued launch (descending, ties broken by queuedAt).
    pub priority: Option<i32>,
    /// Gateway session id whose vault-run artefacts are folded into this session's prompt (Lot 6a).
    pub context_from: Option<String>,
    /// Gates an autonomous session may answer itself; exported as `AIDP_AUTO_APPROVE_GATES`.
    pub auto_approve_gates: Option<Vec<String>>,
    /// Path to a JSON inputs file, handed to the driver as `--inputs-file`.
    pub inputs_file: Option<String>,
    /// Ticket key whose worktree the session runs in. Ignored for `ui` launches.
    #[serde(default)]
    pub worktree: Option<String>,
    /// Where the session runs; defaults to the project checkout.
    #[serde(default)]
    pub workspace: Option<WorkspaceRequest>,
    /// Label of the session; defaults to the first line of the prompt.
    #[serde(default)]
    pub title: Option<String>,
    /// When true, `resume_from` is a Claude Code transcript id rather than a gateway session id.
    #[serde(default)]
    pub external: Option<bool>,
    /// Extra environment variables exported to the session's agent process.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Writers sharing this non-empty group may run together in one workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_writer_group: Option<String>,
    /// Extra `--allowedTools` rules appended to the launch tail.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_tools: Vec<String>,
    /// Project key the session's `rag` MCP server searches; when set the session gets that server and tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rag_project: Option<String>,
    /// Extra directories the session may read and write, appended as `--add-dir` to the launch tail.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub add_dirs: Vec<PathBuf>,
    /// Never relay a permission prompt: `default` becomes `dontAsk`, unallowed calls are denied.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub headless: bool,
    /// Who launches the agent sessions of a native run. Set in process by a flow launch, never read from a request body.
    #[serde(skip)]
    pub agent_executor: crate::models::enums::AgentExecutor,
    /// The MCP servers of the flow launching the session. Never read from a request body.
    #[serde(skip)]
    pub workflow_mcp: Option<super::workflow_mcp::WorkflowMcp>,
}

impl StartRequest {
    /// A launch body from a client: the routing role and stage and the follow-up belong to the gateway and are dropped.
    pub fn from_public_body(body: Value) -> serde_json::Result<Self> {
        let mut request: Self = serde_json::from_value(body)?;
        request.route_role = None;
        request.route_stage = None;
        request.follow_up = None;
        Ok(request)
    }
}
