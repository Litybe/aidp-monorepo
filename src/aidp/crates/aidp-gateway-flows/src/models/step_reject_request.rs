use serde::{Deserialize, Serialize};

/// Optional body of `POST /api/flows/:key/steps/:id/reject`.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepRejectRequest {
    #[serde(default)]
    pub actor: Option<String>,
    #[serde(default)]
    pub report: Option<String>,
}
