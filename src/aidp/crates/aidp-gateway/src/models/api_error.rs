use crate::models::enums::ApiStatus;
use crate::models::ApiRefusal;
use aidp_core::DomainError;
use aidp_integrations::{ErrorKind, HasErrorKind, IntegrationError};

/// A status/code/message triple recovered from a typed error chain, so a
/// handler can map its failure to the right HTTP response without a string
/// compare.
#[derive(Debug)]
pub struct ApiError {
    pub status: ApiStatus,
    pub message: String,
}

/// Converts the first typed error of the chain to an [`ApiStatus`] through its
/// `ErrorKind`, so a new typed error needs only a `HasErrorKind` impl.
impl From<&anyhow::Error> for ApiError {
    fn from(e: &anyhow::Error) -> Self {
        let typed = |error: &(dyn std::error::Error + 'static), kind: ErrorKind| ApiError {
            status: kind.into(),
            message: error.to_string(),
        };
        for cause in e.chain() {
            if let Some(error) = cause.downcast_ref::<DomainError>() {
                return typed(error, error.kind());
            }
            if let Some(error) = cause.downcast_ref::<IntegrationError>() {
                return typed(error, error.kind());
            }
            if let Some(refusal) = cause.downcast_ref::<ApiRefusal>() {
                return ApiError {
                    status: refusal.status,
                    message: refusal.message.clone(),
                };
            }
        }
        if e.chain()
            .any(|c| c.downcast_ref::<std::io::Error>().is_some())
        {
            return ApiError {
                status: ApiStatus::Io,
                message: e.to_string(),
            };
        }
        ApiError {
            status: ApiStatus::BadRequest,
            message: e.to_string(),
        }
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        (&e).into()
    }
}
