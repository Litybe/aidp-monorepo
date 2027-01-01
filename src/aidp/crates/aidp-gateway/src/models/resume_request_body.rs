use crate::lenient_body::lenient;
use aidp_gateway_base::models::origin::Origin;
use serde::Deserialize;

/// Body of `POST /api/sessions/:id/resume`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResumeBody {
    #[serde(deserialize_with = "lenient")]
    pub prompt: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub permission_mode: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub max_budget_usd: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    pub auto_close: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    pub title: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub origin: Option<Origin>,
}
