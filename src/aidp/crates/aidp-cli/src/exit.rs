use crate::models::command_output::CommandOutput;
use aidp_agents::models::enums::agent_error::AgentError;
use aidp_core::domain_error::DomainError;
use aidp_core::exit_status::classify_core;
use aidp_core::models::enums::exit_status::ExitStatus;
use aidp_core::TypedExit;
use aidp_gateway::models::gateway_http_error::GatewayHttpError;
use aidp_gateway::models::gateway_unreachable::GatewayUnreachable;
use aidp_gateway_base::models::enums::api_status::ApiStatus;
use aidp_integrations::IntegrationError;
use aidp_memory::error::MemoryError;
use aidp_unity::error::UnityError;
use aidp_util::carried_error::CarriedError;
use aidp_util::error_kind::HasErrorKind;

/// Classifies an `anyhow::Error` returned from `real_main` into the
/// [`ExitStatus`] the process should terminate with.
///
/// Tries `aidp-core`'s own classification first, then walks the chain for
/// each crate's typed error, then falls back to [`ExitStatus::Internal`] —
/// never [`ExitStatus::NotFound`], which would misreport an unclassified
/// failure as a missing resource.
pub fn classify(e: &anyhow::Error) -> ExitStatus {
    if let Some(status) = classify_core(e) {
        return status;
    }
    for cause in e.chain() {
        if let Some(err) = cause.downcast_ref::<DomainError>() {
            return ExitStatus::from_kind(err.kind());
        }
        if let Some(err) = cause.downcast_ref::<MemoryError>() {
            return ExitStatus::from_kind(err.kind());
        }
        if let Some(err) = cause.downcast_ref::<AgentError>() {
            return ExitStatus::from_kind(err.kind());
        }
        if let Some(err) = cause.downcast_ref::<UnityError>() {
            return ExitStatus::from_kind(err.kind());
        }
        if let Some(err) = cause.downcast_ref::<IntegrationError>() {
            return ExitStatus::from_kind(err.kind());
        }
        if let Some(err) = cause.downcast_ref::<CarriedError>() {
            return ExitStatus::from_kind(err.kind());
        }
    }
    ExitStatus::Internal
}

/// Maps a daemon failure to its exit status; the message is kept as is.
pub(crate) fn daemon_failure(error: anyhow::Error) -> anyhow::Error {
    let message = format!("{error}");
    let status = match error.downcast_ref::<GatewayHttpError>() {
        Some(refusal) => match ApiStatus::from_status(refusal.status) {
            ApiStatus::Unauthorized | ApiStatus::Forbidden | ApiStatus::Conflict => {
                ExitStatus::PolicyRefusal
            }
            ApiStatus::NotFound => ExitStatus::NotFound,
            ApiStatus::BadRequest => ExitStatus::Usage,
            _ => ExitStatus::Internal,
        },
        None if error.is::<GatewayUnreachable>() => ExitStatus::UpstreamFailure,
        None => ExitStatus::Internal,
    };
    TypedExit { status, message }.into()
}

/// The exit status of a finished command: its failure classified, else its own status, else success.
pub fn exit_status(output: &CommandOutput) -> ExitStatus {
    match &output.failure {
        Some(failure) => classify(failure),
        None => output.exit.unwrap_or(ExitStatus::Success),
    }
}

#[cfg(test)]
#[path = "../tests/unit/exit_tests.rs"]
mod exit_tests;
