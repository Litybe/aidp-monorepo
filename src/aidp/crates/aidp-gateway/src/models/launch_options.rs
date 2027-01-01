use aidp_agents::models::enums::permission_mode::PermissionMode;
use serde::{Deserialize, Serialize};

/// What a `launch` and a `prompt` action both say about the session they start.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LaunchOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub permission_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub max_budget_usd: Option<f64>,
    /// Skip launching when the 5h window is at/above this ratio (0-1). Default AIDP_MAX_UTILIZATION or 0.9.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub max_utilization: Option<f64>,
}

impl LaunchOptions {
    /// The permission mode of the started session, `accept_edits` when the action names none.
    pub fn permission_mode(&self) -> String {
        self.permission_mode
            .clone()
            .unwrap_or_else(|| PermissionMode::AcceptEdits.as_wire_str().to_string())
    }
}
