use crate::models::enums::ApiStatus;
use crate::models::error_body::ErrorBody;
use crate::models::ApiRefusal;
use aidp_core::DomainError;
use aidp_integrations::{ErrorKind, HasErrorKind, IntegrationError};
use serde_json::Value;

/// The status and JSON body of a reply, as the route modules hand it to the HTTP layer.
pub type Reply = (u16, Value);

/// A status/code/message triple recovered from a typed error chain, so a
/// handler can map its failure to the right HTTP response without a string
/// compare.
#[derive(Debug)]
pub struct ApiError {
    pub status: ApiStatus,
    pub message: String,
}

impl ApiError {
    pub fn new(status: ApiStatus, message: impl ToString) -> Self {
        ApiError {
            status,
            message: message.to_string(),
        }
    }

    /// The `{error, code}` body every failed request carries.
    pub fn body(&self) -> Value {
        serde_json::to_value(ErrorBody {
            error: self.message.clone(),
            code: self.status.code(),
        })
        .unwrap_or(Value::Null)
    }

    pub fn reply(&self) -> Reply {
        (self.status.status(), self.body())
    }

    /// The reply for a bare HTTP status, kept as given, with the matching `code`.
    pub fn refused(status: u16, message: impl ToString) -> Reply {
        let api = ApiError::new(ApiStatus::from_status(status), message);
        (status, api.body())
    }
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
