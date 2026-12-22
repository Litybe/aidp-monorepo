use serde::{Deserialize, Serialize};

use crate::models::model_update_price::ModelUpdatePrice;

/// One proposed replacement of an existing model id by a newer version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUpdateChange {
    pub old: String,
    pub new: String,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_price: Option<ModelUpdatePrice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_price: Option<ModelUpdatePrice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_date: Option<String>,
}
