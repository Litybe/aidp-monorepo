use crate::models::constants::general_settings::CODE_INVALID;
use crate::models::constants::provider_settings::{
    CODE_EXECUTION_FROM_REMOTE, CODE_SECRET_FROM_REMOTE, MESSAGE_EXECUTION_FROM_REMOTE,
    MESSAGE_INVALID_SETTINGS, MESSAGE_SECRET_FROM_REMOTE,
};
use crate::models::enums::{ApiStatus, SettingsFailure};
use crate::models::provider_settings_error_body::ProviderSettingsErrorBody;
use crate::models::setting_issue::SettingIssue;
use serde_json::Value;

/// Why a provider settings request did not succeed.
#[derive(Debug, Clone, PartialEq)]
pub enum ProviderSettingsFailure {
    /// The body holds refused values, reported one by one.
    Invalid(Vec<SettingIssue>),
    /// A secret value came from a peer that is not on loopback.
    SecretFromRemote,
    /// An execution or environment field, named by its path, changed from a non-loopback peer.
    ExecutionFromRemote(String),
    /// Any other failure, with its status.
    Api(ApiStatus, String),
}

impl From<SettingsFailure> for ProviderSettingsFailure {
    fn from(failure: SettingsFailure) -> Self {
        match failure {
            SettingsFailure::Issues(issues) => Self::Invalid(issues),
            SettingsFailure::Api(status, message) => Self::Api(status, message),
        }
    }
}

impl ProviderSettingsFailure {
    /// The HTTP status and JSON body of the failure.
    pub fn into_reply(self) -> (u16, Value) {
        let (status, body) = match self {
            Self::Invalid(errors) => (
                ApiStatus::BadRequest.status(),
                ProviderSettingsErrorBody {
                    error: MESSAGE_INVALID_SETTINGS.to_string(),
                    code: CODE_INVALID,
                    errors: Some(errors),
                },
            ),
            Self::SecretFromRemote => (
                ApiStatus::Forbidden.status(),
                ProviderSettingsErrorBody {
                    error: MESSAGE_SECRET_FROM_REMOTE.to_string(),
                    code: CODE_SECRET_FROM_REMOTE,
                    errors: None,
                },
            ),
            Self::ExecutionFromRemote(path) => (
                ApiStatus::Forbidden.status(),
                ProviderSettingsErrorBody {
                    error: format!("{MESSAGE_EXECUTION_FROM_REMOTE}: {path}"),
                    code: CODE_EXECUTION_FROM_REMOTE,
                    errors: None,
                },
            ),
            Self::Api(status, message) => (
                status.status(),
                ProviderSettingsErrorBody {
                    error: message,
                    code: status.code(),
                    errors: None,
                },
            ),
        };
        (status, serde_json::to_value(body).unwrap_or(Value::Null))
    }
}
