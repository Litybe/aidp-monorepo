use super::enums::CiRunState;
use serde::{Deserialize, Serialize};

/// The CI run a report describes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CiRunView {
    pub id: String,
    pub url: String,
    pub branch: String,
    pub started_at: String,
    pub updated_at: String,
    pub state: CiRunState,
}
