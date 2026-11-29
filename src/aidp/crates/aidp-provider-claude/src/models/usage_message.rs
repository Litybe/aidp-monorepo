use super::usage_block::UsageBlock;
use serde::Deserialize;

/// The message of a transcript line, as far as usage totals need it.
#[derive(Deserialize)]
pub struct UsageMessage {
    /// Streaming re-emits the same `message.id` 2-4 times as a partial response fills in; the
    /// last occurrence wins per id.
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub usage: Option<UsageBlock>,
}
