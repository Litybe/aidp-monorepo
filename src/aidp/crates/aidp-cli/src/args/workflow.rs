//! The `aidp workflow` subcommand tree.

use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum WorkflowOp {
    /// Compile the run into a Workflow JS script (`<run_dir>/workflow.js` or
    /// `--out`), printing its path. A `plan_tasks:` stage needs a second emit after planning.
    Emit {
        /// Id of the run.
        #[arg(long)]
        run: String,
        /// Where to write the script instead of `<run_dir>/workflow.js`.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Report plan-driven stages: whether `plan.json` is compiled and the
    /// scheduled task graph (waves, concurrency, inserted orderings).
    PlanStatus {
        /// Id of the run.
        #[arg(long)]
        run: String,
    },
}
