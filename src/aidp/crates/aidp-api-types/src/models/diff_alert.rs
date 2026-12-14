use crate::models::enums::diff_alert_kind::DiffAlertKind;
use serde::{Deserialize, Serialize};

/// One Unity hazard attached to a file of a structured diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiffAlert {
    pub path: String,
    pub kind: DiffAlertKind,
}
