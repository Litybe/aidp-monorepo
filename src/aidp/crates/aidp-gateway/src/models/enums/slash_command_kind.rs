use serde::{Deserialize, Serialize};

/// The category of one entry returned by `GET /sessions/:id/commands`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum SlashCommandKind {
    /// A skill declared by a `SKILL.md`.
    Skill,
    /// A slash command.
    Command,
    /// An MCP server.
    Mcp,
}
