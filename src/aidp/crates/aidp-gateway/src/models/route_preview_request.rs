use aidp_agents::RouteKind;
use serde::Deserialize;

/// The body of `POST /api/settings/providers/route-preview`; every field is optional.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RoutePreviewRequest {
    pub role: Option<String>,
    pub model: Option<String>,
    pub kind: RouteKind,
    pub template: Option<String>,
    pub stage: Option<String>,
    pub prompt: String,
}
