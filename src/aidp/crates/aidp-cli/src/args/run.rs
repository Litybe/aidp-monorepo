//! The `aidp run` subcommand tree.

use crate::args::common::DaemonUrl;
use crate::args::parsers::parse_key_value;
use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum RunOp {
    /// Create a run: allocate its id and directory, write its state and print the id.
    Init {
        /// Pipeline id or path.
        #[arg(long)]
        pipeline: String,
        /// The pipeline target (ticket key, PR number, path, ...).
        #[arg(long)]
        target: Option<String>,
        /// JSON object of pipeline inputs.
        #[arg(long)]
        inputs: Option<String>,
    },
    /// `run init` + `workflow emit` in one call. Same flags as `init`, plus
    /// repeatable `--input k=v` (a repeated key accumulates into a JSON array).
    Start {
        /// Pipeline id or path.
        #[arg(long)]
        pipeline: String,
        /// The pipeline target (ticket key, PR number, path, ...).
        #[arg(long)]
        target: Option<String>,
        /// JSON object of pipeline inputs.
        #[arg(long)]
        inputs: Option<String>,
        /// Repeatable `key=value`. A key given more than once accumulates into
        /// a JSON array for that key. The key must not be empty.
        #[arg(long, value_parser = parse_key_value)]
        input: Vec<(String, String)>,
        /// Pre-approve a gate before the first `workflow emit`; repeatable, `*` means
        /// every gated stage. Falls back to `AIDP_AUTO_APPROVE_GATES`.
        #[arg(long = "approve-gate")]
        approve_gate: Vec<String>,
        /// Read the inputs JSON object from this file instead of `--inputs`,
        /// immune to shell quoting of accented text.
        #[arg(long, conflicts_with = "inputs")]
        inputs_file: Option<PathBuf>,
        /// Pin a stage to a model tier, `STAGE=TIER` (low|medium|high|fabulous); repeatable.
        /// Wins over the vault's `models:` policy and over the template.
        #[arg(long = "stage-model", value_name = "STAGE=TIER")]
        stage_model: Vec<String>,
    },
    /// Run a template natively: the daemon (or `--foreground`, in-process) drives every
    /// stage through agent sessions, with no Workflow tool involved.
    Exec {
        /// Pipeline template id or path.
        template: String,
        /// The pipeline target (ticket key, PR number, path, ...).
        #[arg(long)]
        target: Option<String>,
        /// Repeatable `key=value`; a key given more than once accumulates into a JSON array.
        #[arg(long, value_parser = parse_key_value)]
        input: Vec<(String, String)>,
        /// Read the inputs JSON object from this file.
        #[arg(long)]
        inputs_file: Option<PathBuf>,
        /// Agent provider id used by every stage without its own.
        #[arg(long)]
        provider: Option<String>,
        /// Cross this gate without asking; repeatable, `*` means every gate.
        #[arg(long = "approve-gate")]
        approve_gate: Vec<String>,
        /// Drive the run in this process and exit with its verdict instead of asking the daemon.
        #[arg(long)]
        foreground: bool,
        #[command(flatten)]
        url: DaemonUrl,
    },
    /// Print a run's state (text by default; `--format json-compact` for JSON).
    State {
        /// Id of the run.
        #[arg(long)]
        run: String,
    },
    /// Print the stored state of a run: a short summary, or with `--json` the full state
    /// document (what `run-state.json` used to hold; the state lives in the state database).
    Show {
        /// Id of the run.
        run_id: String,
        /// Print the full run state as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Print a human-readable summary of a run.
    Summary {
        /// Omit to summarise the run in flight (the `run-in-flight` marker), as the
        /// Stop hook does.
        #[arg(long)]
        run: Option<String>,
    },
    /// Fold a Workflow result file (`--from`) back into run-state. Exits 0 even
    /// with scope_violations; exits 4 (policy refusal) on a vault leak.
    Reconcile {
        /// Id of the run.
        #[arg(long)]
        run: String,
        /// A file path, or `-` to read the result JSON from stdin.
        #[arg(long)]
        from: String,
    },
    /// Write the typed execution plan of a run to `execution-plan.json` and print its path.
    PlanExec {
        /// Id of the run.
        #[arg(long)]
        run: String,
    },
    /// Persist resume state: Workflow runId, approved gates, `--pending-gate`,
    /// `--crossed-boundary`, or `--from-result`; explicit flags win over the file.
    RecordResume {
        /// Id of the run.
        #[arg(long)]
        run: String,
        /// The Workflow `runId` to resume from.
        #[arg(long)]
        workflow_run_id: Option<String>,
        /// A gate that was approved; repeatable.
        #[arg(long = "approved-gate")]
        approved_gate: Vec<String>,
        /// The gate awaiting a decision.
        #[arg(long = "pending-gate")]
        pending_gate: Option<String>,
        /// The composite boundary the last Workflow pass stopped at.
        #[arg(long = "crossed-boundary")]
        crossed_boundary: Option<String>,
        /// Rebuild the anchor from a saved `workflow-result.json`.
        #[arg(long = "from-result")]
        from_result: Option<PathBuf>,
    },
    /// Read a sub-agent's token usage from the provider transcripts directory.
    StageTokens {
        /// Claude session id.
        #[arg(long)]
        session_id: String,
        /// Sub-agent id within the session.
        #[arg(long)]
        agent_id: String,
        /// Provider transcripts directory; the default location when omitted.
        #[arg(long = "transcripts-dir", alias = "claude-projects-dir")]
        transcripts_dir: Option<PathBuf>,
    },
    /// Replay verify_outputs over a run's declared outputs: annotation only,
    /// exits 0. `--stage` restricts to one stage.
    Verify {
        /// Id of the run.
        #[arg(long)]
        run: String,
        /// Only verify this stage.
        #[arg(long)]
        stage: Option<String>,
    },
}
