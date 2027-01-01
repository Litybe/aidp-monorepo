use aidp_core::domain_error::DomainError;
use aidp_core::models::enums::exit_status::ExitStatus;
use aidp_core::TypedExit;
use aidp_gateway::models::gateway_http_error::GatewayHttpError;
use aidp_gateway::models::gateway_unreachable::GatewayUnreachable;
use aidp_integrations::IntegrationError;
use aidp_util::carried_error::CarriedError;

#[test]
fn ticket_error_not_found_classifies_not_found() {
    let e = anyhow::Error::new(DomainError::NotFound("PIXEL-1".into()));
    assert_eq!(super::classify(&e), ExitStatus::NotFound);
}

#[test]
fn integration_error_config_classifies_usage() {
    let e = anyhow::Error::new(IntegrationError::MissingVariable {
        var: "SONAR_TOKEN",
        remedy: "set SONAR_TOKEN",
    });
    assert_eq!(super::classify(&e), ExitStatus::Usage);
}

#[test]
fn session_error_shutting_down_classifies_upstream_failure() {
    let e = anyhow::Error::new(DomainError::ShuttingDown);
    assert_eq!(super::classify(&e), ExitStatus::UpstreamFailure);
}

#[test]
fn unclassifiable_error_falls_back_to_internal() {
    let e = anyhow::anyhow!("something unexpected happened");
    assert_eq!(super::classify(&e), ExitStatus::Internal);
}

#[test]
fn carried_error_classifies_by_its_kind() {
    let carried = CarriedError::new(DomainError::Conflict("busy".into()));
    let e = anyhow::Error::new(carried);
    assert_eq!(super::classify(&e), ExitStatus::PolicyRefusal);
}

#[test]
fn agent_and_unity_errors_classify_by_their_kind() {
    let agent = anyhow::Error::new(aidp_agents::models::enums::agent_error::AgentError::Config(
        "bad".into(),
    ));
    assert_eq!(super::classify(&agent), ExitStatus::Usage);
    let unity = anyhow::Error::new(aidp_unity::error::UnityError::InvalidValue {
        name: "platform",
        value: "x".into(),
    });
    assert_eq!(super::classify(&unity), ExitStatus::Usage);
}

const UNAUTHORIZED_STATUS: u16 = 401;
const FORBIDDEN_STATUS: u16 = 403;
const CONFLICT_STATUS: u16 = 409;
const NOT_FOUND_STATUS: u16 = 404;
const BAD_REQUEST_STATUS: u16 = 400;
const SERVER_ERROR_STATUS: u16 = 500;
const FAILURE_MESSAGE: &str = "daemon said no";
const UNREACHABLE_MESSAGE: &str = "gateway unreachable (refused)";

/// Builds a daemon failure carrying the given HTTP status.
fn http_failure(status: u16) -> anyhow::Error {
    GatewayHttpError {
        status,
        message: FAILURE_MESSAGE.to_string(),
        code: String::new(),
    }
    .into()
}

/// Extracts the typed exit status a mapped failure carries.
fn mapped_status(error: anyhow::Error) -> ExitStatus {
    super::daemon_failure(error)
        .downcast_ref::<TypedExit>()
        .map(|typed| typed.status)
        .unwrap()
}

/// A 403 reply is a policy refusal.
#[test]
fn daemon_forbidden_maps_to_policy_refusal() {
    assert_eq!(
        mapped_status(http_failure(FORBIDDEN_STATUS)),
        ExitStatus::PolicyRefusal
    );
}

/// A 401 reply is a policy refusal, as in `run exec`.
#[test]
fn daemon_unauthorized_maps_to_policy_refusal() {
    assert_eq!(
        mapped_status(http_failure(UNAUTHORIZED_STATUS)),
        ExitStatus::PolicyRefusal
    );
}

/// A 409 reply is a policy refusal.
#[test]
fn daemon_conflict_maps_to_policy_refusal() {
    assert_eq!(
        mapped_status(http_failure(CONFLICT_STATUS)),
        ExitStatus::PolicyRefusal
    );
}

/// A 404 reply is not found.
#[test]
fn daemon_not_found_maps_to_not_found() {
    assert_eq!(
        mapped_status(http_failure(NOT_FOUND_STATUS)),
        ExitStatus::NotFound
    );
}

/// A 400 reply is a usage error.
#[test]
fn daemon_bad_request_maps_to_usage() {
    assert_eq!(
        mapped_status(http_failure(BAD_REQUEST_STATUS)),
        ExitStatus::Usage
    );
}

/// Any other status is internal, whatever the message says.
#[test]
fn daemon_other_status_maps_to_internal() {
    assert_eq!(
        mapped_status(http_failure(SERVER_ERROR_STATUS)),
        ExitStatus::Internal
    );
}

/// An unreachable daemon is an upstream failure.
#[test]
fn daemon_unreachable_maps_to_upstream_failure() {
    let error: anyhow::Error = GatewayUnreachable {
        message: UNREACHABLE_MESSAGE.to_string(),
    }
    .into();
    assert_eq!(mapped_status(error), ExitStatus::UpstreamFailure);
}

/// The original message survives the mapping unchanged.
#[test]
fn daemon_failure_keeps_message() {
    assert_eq!(
        super::daemon_failure(http_failure(FORBIDDEN_STATUS)).to_string(),
        FAILURE_MESSAGE
    );
}
