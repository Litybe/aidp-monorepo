//! The `aidp skill-rules` subcommand tree.

use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum SkillRulesOp {
    /// Scan the added lines of a diff for skill rule violations and write a findings.json.
    /// Exits 0 either way; violations show as `has_blocking_findings` in the file.
    Check {
        /// Base ref whose merge-base with HEAD the diff starts from.
        #[arg(long, default_value = "master")]
        base: String,
        /// Restrict the check to the rules of this skill; repeat per skill (default: all).
        #[arg(long)]
        skill: Vec<String>,
        /// Repository to diff (default: the current directory).
        #[arg(long)]
        repo: Option<PathBuf>,
        /// Read a unified diff from this file instead of running git.
        #[arg(long)]
        diff_file: Option<PathBuf>,
        /// Where to write the findings.json.
        #[arg(long)]
        out: PathBuf,
        /// Run id recorded in the findings.json.
        #[arg(long)]
        run_id: Option<String>,
    },
}
