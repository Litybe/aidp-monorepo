use aidp_gateway_base::models::enums::api_status::ApiStatus;
use aidp_util::error_kind::{ErrorKind, HasErrorKind};
use std::fmt;

/// A daemon reply with a failure status; `Display` is the user-facing message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayHttpError {
    pub status: u16,
    pub message: String,
    /// The `code` slug of the reply body, empty when it carries none.
    pub code: String,
}

impl fmt::Display for GatewayHttpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for GatewayHttpError {}

impl HasErrorKind for GatewayHttpError {
    fn kind(&self) -> ErrorKind {
        match ApiStatus::from_status(self.status) {
            ApiStatus::BadRequest | ApiStatus::PayloadTooLarge => ErrorKind::Invalid,
            ApiStatus::Unauthorized | ApiStatus::Forbidden => ErrorKind::Unauthorized,
            ApiStatus::NotFound => ErrorKind::NotFound,
            ApiStatus::Conflict => ErrorKind::Conflict,
            ApiStatus::Upstream => ErrorKind::Upstream,
            ApiStatus::Config if self.code == ApiStatus::ShuttingDown.code() => {
                ErrorKind::ShuttingDown
            }
            ApiStatus::Config | ApiStatus::ShuttingDown => ErrorKind::Config,
            ApiStatus::Internal | ApiStatus::Io | ApiStatus::Error => ErrorKind::Internal,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/gateway_http_error_tests.rs"]
mod tests;
