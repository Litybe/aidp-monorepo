use crate::models::api_refusal::ApiRefusal;
use crate::models::enums::api_status::ApiStatus;
use crate::models::enums::store_error::StoreError;
use crate::models::error_body::ErrorBody;
use aidp_agents::models::enums::agent_error::AgentError;
use aidp_core::domain_error::DomainError;
use aidp_integrations::IntegrationError;
use aidp_state::migration_error::MigrationError;
use aidp_state::state_error::StateError;
use aidp_tickets::models::enums::ticket_error::TicketError;
use aidp_unity::error::UnityError;
use aidp_util::carried_error::CarriedError;
use aidp_util::error_kind::{ErrorKind, HasErrorKind};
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

impl ApiError {
    /// The reply of the first typed error of the chain, else `fallback` with the whole message.
    pub fn typed_or(e: &anyhow::Error, fallback: ApiStatus) -> Self {
        let typed = |error: &(dyn std::error::Error + 'static), kind: ErrorKind| ApiError {
            status: kind.into(),
            message: error.to_string(),
        };
        let whole = |status: ApiStatus| ApiError {
            status,
            message: e.to_string(),
        };
        for cause in e.chain() {
            if let Some(error) = cause.downcast_ref::<DomainError>() {
                return typed(error, error.kind());
            }
            if let Some(error) = cause.downcast_ref::<IntegrationError>() {
                return typed(error, error.kind());
            }
            if let Some(error) = cause.downcast_ref::<CarriedError>() {
                // The studio reads 404 as a missing route: a carried "not found" stays a refusal.
                if error.kind() == ErrorKind::NotFound {
                    return whole(fallback);
                }
                return typed(error, error.kind());
            }
            if let Some(refusal) = cause.downcast_ref::<ApiRefusal>() {
                return ApiError {
                    status: refusal.status,
                    message: refusal.message.clone(),
                };
            }
            if let Some(error) = cause.downcast_ref::<AgentError>() {
                if matches!(error, AgentError::UnknownProvider { .. }) {
                    return whole(fallback);
                }
                let mut reply = whole(error.kind().into());
                if let Some(message) = error.config_message() {
                    reply.message = message;
                }
                return reply;
            }
            if let Some(error) = cause.downcast_ref::<UnityError>() {
                return whole(error.kind().into());
            }
            if let Some(error) = cause.downcast_ref::<StoreError>() {
                return whole(error.kind().into());
            }
        }
        if e.chain().any(|c| c.is::<std::io::Error>()) {
            return whole(ApiStatus::Io);
        }
        if e.chain().any(is_internal) {
            return whole(ApiStatus::Internal);
        }
        whole(fallback)
    }
}

/// A failure of the machine, never of what the caller sent.
fn is_internal(cause: &(dyn std::error::Error + 'static)) -> bool {
    cause.is::<rusqlite::Error>()
        || cause.is::<StateError>()
        || cause.is::<MigrationError>()
        || cause.is::<TicketError>()
}

/// An untyped error is a refused request: most of them are validation messages.
impl From<&anyhow::Error> for ApiError {
    fn from(e: &anyhow::Error) -> Self {
        ApiError::typed_or(e, ApiStatus::BadRequest)
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        (&e).into()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/api_error_tests.rs"]
mod api_error_tests;
