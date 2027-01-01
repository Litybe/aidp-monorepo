//! The `aidp gate` subcommand tree.

use clap::Subcommand;

#[derive(Subcommand)]
pub enum GateOp {
    /// Record the approval, re-emit `workflow.js` (the only writer of that
    /// file), and print the exact object to hand the `Workflow` tool to resume.
    Approve {
        /// Id of the run.
        #[arg(long)]
        run: String,
        /// Name of the gated stage being approved.
        #[arg(long)]
        gate: String,
        /// The Workflow `runId` to resume from.
        #[arg(long)]
        workflow_run_id: Option<String>,
    },
    /// Record that this gate was rejected — no re-emit, the run stays paused.
    Abort {
        /// Id of the run.
        #[arg(long)]
        run: String,
        /// Name of the gated stage being rejected.
        #[arg(long)]
        gate: String,
    },
    /// Record that this gate is awaiting a decision, *before* asking the user,
    /// so a resume can re-propose the same gate after a lost transcript.
    Pending {
        /// Id of the run.
        #[arg(long)]
        run: String,
        /// Name of the gated stage awaiting a decision.
        #[arg(long)]
        gate: String,
        /// The Workflow `runId` to resume from.
        #[arg(long)]
        workflow_run_id: Option<String>,
    },
}
