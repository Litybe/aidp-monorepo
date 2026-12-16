use aidp_api_types::UpdateWhen;
use serde::Deserialize;

/// Body of `POST /api/update/apply`.
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateApplyRequest {
    pub when: UpdateWhen,
}
