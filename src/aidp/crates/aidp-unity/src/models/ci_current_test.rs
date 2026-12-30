use serde::{Deserialize, Serialize};

/// The test being run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CiCurrentTest {
    pub name: String,
    pub started_at: String,
}
