use super::enums::update_state::UpdateState;
use super::enums::update_when::UpdateWhen;
use serde::{Deserialize, Serialize};

/// Body of `GET /api/update`: the running version, the latest release and the update state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub current: String,
    /// Absent until a release check succeeded.
    pub latest: Option<String>,
    pub latest_tag: Option<String>,
    pub available: bool,
    pub state: UpdateState,
    pub error: Option<String>,
    /// Set while an install is requested and not yet done.
    pub pending_when: Option<UpdateWhen>,
    /// No session running, none queued: the moment an idle install starts.
    pub idle: bool,
}
