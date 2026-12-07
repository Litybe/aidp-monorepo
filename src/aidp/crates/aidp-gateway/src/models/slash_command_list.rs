use crate::models::slash_command_item::SlashCommandItem;
use serde::{Deserialize, Serialize};

/// Body of `GET /sessions/:id/commands`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlashCommandList {
    pub items: Vec<SlashCommandItem>,
}
