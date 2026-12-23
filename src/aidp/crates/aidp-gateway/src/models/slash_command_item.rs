use crate::models::enums::slash_command_kind::SlashCommandKind;
use serde::{Deserialize, Serialize};

/// One skill, command or MCP server a session can use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SlashCommandItem {
    pub name: String,
    pub kind: SlashCommandKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub description: Option<String>,
}
