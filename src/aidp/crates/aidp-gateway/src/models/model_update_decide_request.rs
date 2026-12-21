use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::models::enums::model_update_decision::ModelUpdateDecision;

/// Request body for deciding a model update proposal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelUpdateDecideRequest {
    pub decision: ModelUpdateDecision,
    #[serde(default)]
    pub map: BTreeMap<String, String>,
}
