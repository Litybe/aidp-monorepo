use crate::models::enums::slash_command_kind::SlashCommandKind;
use serde::{Deserialize, Serialize};

/// One skill, command or MCP server a session can use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlashCommandItem {
    pub name: String,
    pub kind: SlashCommandKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}
