use crate::models::enums::ref_type::RefType;
use serde::{Deserialize, Serialize};

/// A pointer from a memory to the issue, pull request or run that taught it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct MemoryRef {
    #[serde(rename = "type")]
    pub ref_type: RefType,
    pub id: String,
}
