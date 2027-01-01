//! The `aidp scope` subcommand tree.

use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum ScopeOp {
    /// Print the write scope a stage declares.
    Resolve {
        /// Id of the run.
        #[arg(long)]
        run: String,
        /// Name of the stage.
        #[arg(long)]
        stage: String,
    },
    /// Check one path against a stage's declared scope.
    Check {
        /// Path to check.
        #[arg(long)]
        path: PathBuf,
        /// Id of the run; falls back to `$AIDP_RUN`.
        #[arg(long)]
        run: Option<String>,
        /// Name of the stage; falls back to `$AIDP_STAGE`.
        #[arg(long)]
        stage: Option<String>,
    },
    /// Verify git history against each successful stage's declared scope. Exits 6
    /// on scope violations, and 4 (checked first) on a vault leak.
    Verify {
        /// Id of the run.
        #[arg(long)]
        run: String,
    },
}
