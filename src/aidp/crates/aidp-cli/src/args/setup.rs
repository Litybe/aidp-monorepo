//! The `aidp setup` subcommand tree.

use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum SetupOp {
    /// Merge hooks from an example file into target settings.json. Idempotent.
    MergeHooks {
        /// Example settings file holding the hooks to add.
        #[arg(long)]
        example: PathBuf,
        /// Settings file to merge the hooks into.
        #[arg(long)]
        target: PathBuf,
        /// Skip writing — print what would change.
        #[arg(long)]
        dry_run: bool,
    },
    /// Generate the restricted agent personas (`aidp-<role>-ro.md`) that
    /// `settings.tool_enforcement: strict` needs, into the Claude Code agent registry.
    Agents {
        /// Registry directory to write into; defaults to `~/.claude/agents/`.
        #[arg(long)]
        dest: Option<PathBuf>,
        /// Overwrite an existing registry file; without it an existing target
        /// refuses the whole command.
        #[arg(long)]
        force: bool,
    },
    /// Share the skills in `~/.agents/skills` and the MCP servers in `~/.agents/mcp.json`
    /// with every provider (Claude, Antigravity). Dry run unless `--apply`.
    Shared {
        /// Execute the plan instead of only printing it.
        #[arg(long)]
        apply: bool,
    },
}
