use serde::{Deserialize, Serialize};

/// Content of `memory/model.json`: what the operator chose for the model service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelSettingsFile {
    pub autostart: bool,
    /// Minutes without a use before the model is unloaded; `0` keeps it loaded; absent means the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_unload_minutes: Option<u64>,
}
