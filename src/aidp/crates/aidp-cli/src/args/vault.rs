//! The `aidp vault` subcommand tree.

use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum VaultOp {
    /// Show which vault resolves for this workspace, and how it was found.
    Status,
    /// Create the vault skeleton and record it in `~/.aidp/config.json`.
    /// The path is `--vault`, else whatever `status` resolves.
    Init {
        /// Do not write `~/.aidp/config.json`.
        #[arg(long)]
        no_config: bool,
    },
    /// Move the legacy state files the database replaced out of the vault and the state
    /// directory into `<state_dir>/legacy-archive/<UTC timestamp>/`. Dry run unless `--apply`.
    /// Stop the daemon first.
    ArchiveLegacy {
        /// Perform the move; without it the command only prints what would move.
        #[arg(long, conflicts_with = "dry_run")]
        apply: bool,
        /// Only print what would move (the default).
        #[arg(long)]
        dry_run: bool,
        /// Archive a category even when it has blockers (see docs/legacy-archive.md).
        #[arg(long)]
        force: bool,
        /// State directory of the daemon (default: $AIDP_GATEWAY_DIR or ~/.aidp/gateway).
        #[arg(long)]
        state_dir: Option<PathBuf>,
    },
}
