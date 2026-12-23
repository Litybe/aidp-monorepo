use serde::{Deserialize, Serialize};

use crate::models::enums::model_update_status::ModelUpdateStatus;
use crate::models::model_update_change::ModelUpdateChange;
use crate::models::model_update_codename::ModelUpdateCodename;

/// Persisted proposal written by `model_bump.py` in the gateway state directory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ModelUpdateProposal {
    pub id: String,
    pub created_at: String,
    pub updated_at: String,
    pub status: ModelUpdateStatus,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub changes: Vec<ModelUpdateChange>,
    #[serde(default)]
    pub codenames: Vec<ModelUpdateCodename>,
}
