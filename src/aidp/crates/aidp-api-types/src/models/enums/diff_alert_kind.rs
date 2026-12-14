use serde::{Deserialize, Serialize};

/// Kind of Unity hazard flagged on a diff file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum DiffAlertKind {
    MissingMeta,
    OrphanMeta,
    ConflictMarker,
    DuplicateGuid,
}
