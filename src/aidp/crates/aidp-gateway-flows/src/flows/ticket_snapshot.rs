use aidp_flows::FlowState;
use aidp_gateway_base::models::constants::flow_execution::{TICKET_PROJECT, TICKET_SERVICE};
use aidp_gateway_base::models::constants::flow_inputs::TICKET_SUMMARY;
use aidp_tickets::model::{IssueType, Source, Status, Ticket};

/// Project reference supplied by an external ticket or by a local ticket's service.
pub fn project_name(ticket: &serde_json::Value) -> Option<&str> {
    [TICKET_PROJECT, TICKET_SERVICE]
        .iter()
        .find_map(|field| ticket.get(*field)?.as_str())
}

/// The service a flow run is indexed under: `service` first, the reverse of [`project_name`].
pub fn ticket_service(ticket: &serde_json::Value) -> Option<&str> {
    ticket
        .get(TICKET_SERVICE)
        .and_then(serde_json::Value::as_str)
        .or_else(|| project_name(ticket))
}

/// A probe-compatible ticket snapshot when a flow was started without a local note.
pub fn ticket(state: &FlowState) -> Option<Ticket> {
    if let Ok(ticket) = serde_json::from_value(state.ticket.clone()) {
        return Some(ticket);
    }
    let summary = state
        .ticket
        .get(TICKET_SUMMARY)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    Some(Ticket {
        r#type: state
            .ticket
            .get(aidp_gateway_base::models::constants::flow_execution::TICKET_TYPE)
            .and_then(serde_json::Value::as_str)
            .and_then(|value| value.parse().ok())
            .unwrap_or(IssueType::Task),
        status: Status::InProgress,
        ..Ticket::new(
            super::pipeline_inputs::ticket_key(state),
            Source::Github,
            summary,
            project_name(&state.ticket)?,
            chrono::Utc::now(),
        )
    })
}
