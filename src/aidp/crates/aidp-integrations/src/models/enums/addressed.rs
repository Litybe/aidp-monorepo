use serde::{Deserialize, Serialize};

/// Advisory signal that a review thread was already addressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Addressed {
    Direct,
    Indirect,
    #[default]
    No,
}
