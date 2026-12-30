use super::{CiPlatformProgress, CiRunView};
use serde::{Deserialize, Serialize};

/// The latest CI test run of a flow's branch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CiTestsReport {
    pub run: CiRunView,
    pub platforms: Vec<CiPlatformProgress>,
}
