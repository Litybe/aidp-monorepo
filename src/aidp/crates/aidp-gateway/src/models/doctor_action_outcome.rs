use crate::models::enums::DoctorAction;
use serde::{Deserialize, Serialize};

/// What the daemon did with the action of a diagnosis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "DoctorOutcome"))]
#[serde(rename_all = "camelCase")]
pub struct DoctorActionOutcome {
    pub action: DoctorAction,
    /// `<incident id>:action`: an action is executed at most once per incident.
    pub idempotency_key: String,
    pub ok: bool,
    pub detail: String,
    pub at: String,
    /// This action lifted a ticket ceiling. Incidents saved without it say so in `detail` only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub budget_raised: bool,
}
