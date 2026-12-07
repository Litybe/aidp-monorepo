use super::model_choice::ModelChoice;
use serde::Serialize;

/// Body of `GET /api/sessions/launch-defaults`: what a new session of `provider` starts with.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LaunchDefaults {
    pub provider: String,
    /// Always absent: a new session starts on the CLI's own default model.
    pub model: Option<String>,
    /// The catalog of the provider; each `defaultEffort` is the effort picked first (absent: none).
    pub models: Vec<ModelChoice>,
    pub permission_modes: Vec<String>,
    pub permission_mode: String,
    pub permission_note: Option<String>,
    pub tiers: Vec<String>,
}
