use serde::Serialize;

use super::setting_issue::SettingIssue;

/// The error body of the provider settings routes; `errors` is present on a refused body only.
#[derive(Debug, Clone, Serialize)]
pub struct ProviderSettingsErrorBody {
    pub error: String,
    pub code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<Vec<SettingIssue>>,
}
