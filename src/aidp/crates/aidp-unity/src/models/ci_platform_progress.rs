use super::enums::TestPlatform;
use super::{CiCurrentTest, CiTestProgress};
use serde::{Deserialize, Serialize};

/// Progress of one test platform.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CiPlatformProgress {
    /// `EditMode` or `PlayMode`.
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub platform: TestPlatform,
    pub total: u32,
    pub passed: u32,
    pub failed: u32,
    pub skipped: u32,
    pub current: Option<CiCurrentTest>,
    pub finished: bool,
    pub seconds: f64,
    pub previous_seconds: Option<f64>,
    pub tests: Vec<CiTestProgress>,
}
