//! The `aidp knowledge` subcommand tree.

use clap::Subcommand;
use std::path::PathBuf;

/// `aidp knowledge ...`: read side of `<vault>/Knowledge/<repo>/`, mainly for
/// `resolve`, which computes the create-or-update decision instead of asking an agent.
#[derive(Subcommand)]
pub enum KnowledgeOp {
    /// List the base: transverse notes, then one line per feature note.
    List {
        /// Where the base is located.
        #[command(flatten)]
        loc: KnowledgeLoc,
    },
    /// Decide whether a feature has a note (`update`) or needs one (`create`, with
    /// the path to write); `ambiguous` means several notes are close: read them.
    Resolve {
        /// The feature this run is about. Repeatable, and Jira keys count — a
        /// note's `tickets:` is matched too. `--name "A" --name PIXEL-1234`.
        #[arg(long = "name", required = true)]
        names: Vec<String>,
        /// Where the base is located.
        #[command(flatten)]
        loc: KnowledgeLoc,
    },
    /// Regenerate the knowledge index notes (`_<repo>.md`, `Features/_Features.md`,
    /// `_Knowledge.md`) for every documented project. Run it after hand-editing.
    Index,
    /// Print the resolved paths of both layers.
    Path {
        /// Where the base is located.
        #[command(flatten)]
        loc: KnowledgeLoc,
    },
    /// Base-wide health: feature/root-note counts, size, oversized notes,
    /// colliding handles, and the adoption count for `files:`.
    Stats {
        /// Where the base is located.
        #[command(flatten)]
        loc: KnowledgeLoc,
    },
    /// Mark a feature note superseded by upserting `status`, `valid_until`,
    /// `superseded_by` and optional `supersede_reason` in its frontmatter; never deletes it.
    Supersede {
        /// Slug of the note being superseded.
        #[arg(long)]
        slug: String,
        /// Slug of the note that replaces it.
        #[arg(long = "by")]
        by: String,
        /// Why the note is superseded.
        #[arg(long)]
        reason: Option<String>,
        /// Where the base is located.
        #[command(flatten)]
        loc: KnowledgeLoc,
    },
    /// Date every feature note's `files:` against git history, cache the result in
    /// `<knowledge_dir>/.aidp-stale.json` and print the report; never fails.
    Stale {
        /// Where the base is located.
        #[command(flatten)]
        loc: KnowledgeLoc,
    },
    /// Read-only report on forks, dangling `superseded_by` pointers and notes whose
    /// `files:` are all gone. Always exits 0.
    Gc {
        /// Where the base is located.
        #[command(flatten)]
        loc: KnowledgeLoc,
    },
}

/// How the knowledge base is located, in precedence order.
/// The vault and workspace come from the global `--vault` and `--workspace-root`.
#[derive(clap::Args, Clone)]
pub struct KnowledgeLoc {
    /// The base directory itself. Wins over everything else.
    #[arg(long)]
    pub knowledge_dir: Option<PathBuf>,
    /// Take it from a run's state. Falls back to `$AIDP_RUN`, which every stage
    /// prompt exports — so inside a stage this needs no flag at all.
    #[arg(long)]
    pub run: Option<String>,
}
