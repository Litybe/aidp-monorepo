//! The `aidp git` subcommand tree.

use crate::args::parsers::{parse_overlap, parse_window};
use clap::Subcommand;

#[derive(Subcommand)]
pub enum GitOp {
    /// Commit-by-commit verdicts (success | hotfixed | reverted) over the
    /// last 200 commits, via `aidp_core::gitlog`.
    Outcomes {
        /// Only consider commits since this date/ref (passed to `git log --since`).
        #[arg(long)]
        since: Option<String>,
        /// Number of following commits examined for a revert or hotfix (at least 1).
        #[arg(long, default_value = "20", value_parser = parse_window)]
        window: usize,
        /// Share of touched files that must overlap for a follow-up to count, in 0..=1.
        #[arg(long, default_value = "0.5", value_parser = parse_overlap)]
        overlap: f32,
    },
}
