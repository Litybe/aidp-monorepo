use aidp_api_types::models::enums::update_when::UpdateWhen;
use serde::Serialize;

/// Body of the update apply call.
#[derive(Serialize)]
pub struct UpdateApplyBody {
    pub when: UpdateWhen,
}
