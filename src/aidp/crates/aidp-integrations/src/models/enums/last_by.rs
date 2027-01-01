use serde::{Deserialize, Serialize};

/// Who wrote the last comment of a review thread, relative to the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum LastBy {
    Me,
    #[default]
    Other,
}
