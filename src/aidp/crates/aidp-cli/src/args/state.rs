//! The `aidp state` subcommand tree.

use crate::args::common::StateDirArgs;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum StateOp {
    /// Point the state database at the vault given by `--vault` after the vault folder moved or was
    /// renamed: updates the recorded vault, the import markers and the run paths. Stop the daemon first.
    Rebind {
        #[command(flatten)]
        state: StateDirArgs,
    },
    /// List the legacy imports (tickets, runs, flows, sessions) that were given up after failing the
    /// same way several times; `--retry` forgets them and imports again. Stop the daemon first.
    Import {
        /// Forget the given-up imports and run them again now.
        #[arg(long)]
        retry: bool,
        #[command(flatten)]
        state: StateDirArgs,
    },
    /// Rebuild the state database without its free pages and refresh the query statistics, which
    /// keeps reads fast on a spinning disk. Stop the daemon first.
    Vacuum {
        #[command(flatten)]
        state: StateDirArgs,
    },
}
