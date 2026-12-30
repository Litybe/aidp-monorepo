use serde::{Deserialize, Serialize};

/// Whether a CI test run still writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum CiRunState {
    Running,
    Finished,
    Interrupted,
}
