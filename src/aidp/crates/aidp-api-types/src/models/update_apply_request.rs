use serde::{Deserialize, Serialize};

use crate::models::enums::update_when::UpdateWhen;

/// Body of `POST /api/update/apply`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpdateApplyRequest {
    pub when: UpdateWhen,
}
