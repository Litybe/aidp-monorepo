use serde::{Deserialize, Serialize};

/// Whether a checkpoint rewind restores files only or also branches the conversation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum RewindMode {
    #[default]
    CodeOnly,
    CodeAndConversation,
}
