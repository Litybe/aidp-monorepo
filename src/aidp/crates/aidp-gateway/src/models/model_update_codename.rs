use serde::{Deserialize, Serialize};

use crate::models::model_update_price::ModelUpdatePrice;

/// One new codename model that can replace one of the listed current ids.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUpdateCodename {
    pub id: String,
    pub series: String,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<ModelUpdatePrice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_date: Option<String>,
    #[serde(default)]
    pub replaceable: Vec<String>,
}
