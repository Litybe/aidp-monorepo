use crate::models::api_error::ApiError;
use crate::models::enums::api_status::ApiStatus;
use crate::models::enums::flow_engine_error::FlowEngineError;
use crate::models::enums::store_error::StoreError;
use aidp_agents::models::enums::agent_error::AgentError;
use aidp_state::state_error::StateError;
use aidp_tickets::models::enums::ticket_error::TicketError;
use aidp_unity::error::UnityError;

fn reply<E: std::error::Error + Send + Sync + 'static>(error: E) -> (ApiStatus, String) {
    let api = ApiError::from(anyhow::Error::new(error));
    (api.status, api.message)
}

#[test]
fn an_agent_error_answers_its_kind_without_the_config_prefix() {
    assert_eq!(
        reply(AgentError::Config("bad id".into())),
        (ApiStatus::Config, "bad id".to_string())
    );
    assert_eq!(
        reply(AgentError::NotFound("no session".into())),
        (ApiStatus::NotFound, "no session".to_string())
    );
}

#[test]
fn unity_and_store_errors_answer_their_kind_with_the_outer_message() {
    let refused = UnityError::CowRefused {
        reason: "dirty".into(),
    };
    assert_eq!(
        reply(refused),
        (
            ApiStatus::Conflict,
            "cow operation refused: dirty".to_string()
        )
    );
    let unreadable = anyhow::Error::new(StoreError::Unreadable {
        path: "a.json".into(),
        reason: "eof".into(),
    });
    assert_eq!(ApiError::from(unreadable).status, ApiStatus::Io);
}

#[test]
fn a_database_or_ticket_store_failure_is_internal_not_a_bad_request() {
    assert_eq!(
        reply(rusqlite::Error::QueryReturnedNoRows).0,
        ApiStatus::Internal
    );
    assert_eq!(
        reply(StateError::NoFileName { path: "x".into() }).0,
        ApiStatus::Internal
    );
    let read = TicketError::Read {
        what: "listing tickets".into(),
        source: anyhow::anyhow!("disk"),
    };
    assert_eq!(
        reply(read),
        (ApiStatus::Internal, "listing tickets failed".to_string())
    );
}

#[test]
fn a_fallback_status_applies_to_untyped_errors_only() {
    let untyped = anyhow::anyhow!("already running");
    let api = ApiError::typed_or(&untyped, ApiStatus::Conflict);
    assert_eq!(api.status, ApiStatus::Conflict);
    assert_eq!(api.message, "already running");
    let internal = anyhow::Error::new(rusqlite::Error::QueryReturnedNoRows);
    assert_eq!(
        ApiError::typed_or(&internal, ApiStatus::Conflict).status,
        ApiStatus::Internal
    );
}

#[test]
fn an_unknown_provider_or_a_carried_not_found_stays_the_refusal_of_the_route() {
    let unknown = || {
        anyhow::Error::new(AgentError::UnknownProvider {
            name: "nope".into(),
            origin: aidp_agents::ProviderOrigin::LaunchOverride,
        })
    };
    assert_eq!(ApiError::from(unknown()).status, ApiStatus::BadRequest);
    let on_ticket = ApiError::typed_or(&unknown(), ApiStatus::Conflict);
    assert_eq!(on_ticket.status, ApiStatus::Conflict);

    let flow = FlowEngineError::NotFound("unknown flow `x`".into()).carried();
    let api = ApiError::from(flow);
    assert_eq!(api.status, ApiStatus::BadRequest);
    assert_eq!(api.message, "unknown flow `x`");
}
