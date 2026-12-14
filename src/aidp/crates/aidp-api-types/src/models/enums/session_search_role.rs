use serde::{Deserialize, Serialize};

/// Speaker or source role of a full-text session search hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum SessionSearchRole {
    User,
    Assistant,
    Tool,
}
