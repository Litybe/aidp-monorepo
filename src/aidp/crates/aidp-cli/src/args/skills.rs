//! The `aidp skills` subcommand tree.

use clap::Subcommand;

#[derive(Subcommand)]
pub enum SkillsOp {
    /// Resolve a skill name to its SKILL.md.
    Resolve {
        /// Skill name.
        name: String,
    },
    /// List the discoverable skills.
    List,
}
