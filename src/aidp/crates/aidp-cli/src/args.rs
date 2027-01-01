//! The clap root: `Cli` and `Cmd`; each subcommand tree has its own module.

use self::agents::AgentsOp;
use self::cost::CostOp;
use self::findings::FindingsOp;
use self::gate::GateOp;
use self::git::GitOp;
use self::knowledge::KnowledgeOp;
use self::pipeline::PipelineOp;
use self::run::RunOp;
use self::scope::ScopeOp;
use self::setup::SetupOp;
use self::skill_rules::SkillRulesOp;
use self::skills::SkillsOp;
use self::state::StateOp;
use self::vault::VaultOp;
use self::workflow::WorkflowOp;
use crate::models::format_arg::FormatArg;
use clap::{ArgAction, ArgGroup, Parser, Subcommand};
use std::path::PathBuf;

pub mod agents;
pub mod common;
pub mod cost;
pub mod findings;
pub mod flow;
pub mod gate;
pub mod gateway;
pub mod gh;
pub mod git;
pub mod knowledge;
pub mod mcp;
pub mod memory;
pub mod parsers;
pub mod pipeline;
pub mod project;
pub mod run;
pub mod scope;
pub mod setup;
pub mod skill_rules;
pub mod skills;
pub mod state;
pub mod tickets;
pub mod unity;
pub mod vault;
pub mod workflow;

/// Exit-code table appended to `aidp --help`, pointing at the full reference.
const EXIT_CODES_AFTER_HELP: &str = "Exit codes: 0 success, 1 internal, 2 hook wake, 3 not found, 4 policy refusal, 5 upstream failure, 6 negative verdict, 7 usage. See the \"Exit codes\" section of README.md.";

#[derive(Parser)]
#[command(
    name = "aidp",
    version,
    about = "ai-dev-pipeline v7 helper: compiles pipelines into Workflow scripts and manages runs, the vault, tickets and flows",
    after_help = EXIT_CODES_AFTER_HELP
)]
pub struct Cli {
    /// Workspace to act on instead of the current directory.
    #[arg(long, global = true, value_name = "PATH")]
    pub workspace_root: Option<PathBuf>,
    /// Obsidian vault to use instead of `AIDP_VAULT`, `~/.aidp/config.json` or auto-detection.
    #[arg(long, global = true, value_name = "PATH")]
    pub vault: Option<PathBuf>,
    /// Ignore any vault and keep artefacts in the repo (`.aidp/pipelines/`).
    #[arg(long, global = true, conflicts_with = "vault")]
    pub no_vault: bool,
    /// Leave the compile-time `## Knowledge` block out of the stage prompts.
    #[arg(long, global = true)]
    pub no_knowledge: bool,
    /// Output format. Each command keeps its own default when omitted.
    #[arg(long, global = true, value_enum, value_name = "FORMAT")]
    pub format: Option<FormatArg>,
    /// More diagnostics on stderr; repeat for more (`-vv`).
    #[arg(short, long, global = true, action = ArgAction::Count)]
    pub verbose: u8,
    /// The command to run.
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Validate a pipeline YAML (schema + composition: refs, cycles, inputs).
    #[command(group(ArgGroup::new("validate_target").required(true).args(["pipeline", "all"])))]
    Validate {
        /// Pipeline id or path to validate.
        #[arg(value_name = "ID_OR_PATH")]
        pipeline: Option<String>,
        /// Validate every discoverable pipeline.
        #[arg(long, conflicts_with = "inputs")]
        all: bool,
        /// Cold-validate a JSON inputs object against the pipeline's `inputs:`
        /// contract (required/values/default), without starting a run.
        #[arg(long)]
        inputs: Option<String>,
    },
    /// Discover pipelines: `list` them, `show` one, or `expand` its compositions.
    Pipeline {
        /// The pipeline operation.
        #[command(subcommand)]
        op: PipelineOp,
    },
    /// Run lifecycle: init, start, state, summary, reconcile, resume anchors.
    Run {
        /// The run operation.
        #[command(subcommand)]
        op: RunOp,
    },
    /// Scope checking.
    Scope {
        /// The scope operation.
        #[command(subcommand)]
        op: ScopeOp,
    },
    /// Discover registered agents.
    Agents {
        /// The agents operation.
        #[command(subcommand)]
        op: AgentsOp,
    },
    /// Resolve a skill name.
    Skills {
        /// The skills operation.
        #[command(subcommand)]
        op: SkillsOp,
    },
    /// Check the stage diff against the rules of the loaded skills.
    SkillRules {
        /// The skill-rules operation.
        #[command(subcommand)]
        op: SkillRulesOp,
    },
    /// Topo-sort a pipeline.
    Topo {
        /// Pipeline id or path to sort.
        #[arg(long)]
        pipeline: String,
    },
    /// Render run progress (markdown).
    Progress {
        /// Id of the run to render.
        #[arg(long)]
        run: String,
    },
    /// Gate lifecycle: approve/abort/pending. Persists the decision then hands
    /// back exactly what the driver needs to act on it.
    Gate {
        /// The gate operation.
        #[command(subcommand)]
        op: GateOp,
    },
    /// GitHub verbs (pull requests, checks, review threads, workflow runs) through the `gh` CLI.
    Gh {
        /// The GitHub operation.
        #[command(subcommand)]
        op: gh::Op,
    },
    /// Unity verbs: run the EditMode/PlayMode tests, make the editor ready.
    Unity {
        /// The Unity operation.
        #[command(subcommand)]
        op: unity::UnityOp,
    },
    /// Facts about a project directory (stack detection).
    Project {
        /// The project operation.
        #[command(subcommand)]
        op: project::ProjectOp,
    },
    /// Run the local mock HTTP server.
    Mock {
        /// Address to listen on.
        #[arg(long, default_value = "127.0.0.1:8765")]
        addr: String,
        /// Directory holding the mock fixtures.
        #[arg(long, default_value = "fixtures/mocks")]
        data: PathBuf,
    },
    /// v7 engine: compile a run into a Claude Code Workflow script.
    Workflow {
        /// The workflow operation.
        #[command(subcommand)]
        op: WorkflowOp,
    },
    /// v7: the Obsidian vault that holds everything pipelines produce.
    Vault {
        /// The vault operation.
        #[command(subcommand)]
        op: VaultOp,
    },
    /// The state database: re-point it at a vault that moved.
    State {
        /// The state operation.
        #[command(subcommand)]
        op: StateOp,
    },
    /// v7: the per-project knowledge base — its two layers, and the
    /// create-or-update decision for a feature note.
    Knowledge {
        /// The knowledge operation.
        #[command(subcommand)]
        op: KnowledgeOp,
    },
    /// The resident control plane: headless claude sessions, automations
    /// (cron / webhook / event), HTTP API + SSE for the viewer.
    Gateway {
        /// The gateway operation.
        #[command(subcommand)]
        op: gateway::Op,
    },
    /// The ticket backlog, kept in the aidp state database and only ever written by
    /// `aidp`: an agent must never touch a ticket's state or text any other way.
    Ticket {
        /// The ticket operation.
        #[command(subcommand)]
        op: tickets::Op,
    },
    /// Ticket flows: validate a definition, start and drive a run through the daemon.
    Flow {
        /// The flow operation.
        #[command(subcommand)]
        op: flow::Op,
    },
    /// RAG over the project corpus: index and search BIBLE, docs, C# code and tickets.
    Rag {
        /// The rag operation.
        #[command(subcommand)]
        op: memory::RagOp,
    },
    /// MCP servers that give agent sessions native tools, such as `rag_search`.
    Mcp {
        /// The MCP server to run.
        #[command(subcommand)]
        op: mcp::McpOp,
    },
    /// Project memory: lessons and decisions injected into pipeline stages.
    Memory {
        /// The memory operation.
        #[command(subcommand)]
        op: memory::MemoryOp,
    },
    /// Self-check: binary, templates, agents, hooks, schemas, vault.
    Doctor,
    /// List runs found in the vault, and under `.aidp/pipelines/` in the current workspace.
    Status,
    /// Setup helpers (cross-platform JSON merge for hooks, etc.).
    Setup {
        /// The setup operation.
        #[command(subcommand)]
        op: SetupOp,
    },
    /// Cost measurement: per-run breakdown, JSONL ledger, counterfactual and
    /// anomaly detection. Never changes a `model:` or makes a routing decision.
    Cost {
        /// The cost operation.
        #[command(subcommand)]
        op: CostOp,
    },
    /// Git history as a differed signal: commit outcomes (revert, hotfix,
    /// success) derived from history, never from the reply envelope.
    Git {
        /// The git operation.
        #[command(subcommand)]
        op: GitOp,
    },
    /// Deterministic findings.json merge: fold N axis reviews into
    /// one canonical verdict mechanically instead of via a synthesis model.
    Findings {
        /// The findings operation.
        #[command(subcommand)]
        op: FindingsOp,
    },
}

#[cfg(test)]
#[path = "../tests/unit/args_tests.rs"]
mod args_parsing;
