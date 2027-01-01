//! Control routes of one session: `POST /api/sessions/:id/<verb>`.

use aidp_agents::models::enums::agent_error::AgentError;
use aidp_gateway_base::models::constants::http_api::CANCEL_VERB;
use aidp_gateway_sessions::sessions::SessionManager;
use serde_json::Value;
use tiny_http::Method;

/// A reply to a question the agent does not hold is a refused request (400), not a missing route.
fn refused_reply(error: anyhow::Error) -> anyhow::Error {
    match error.downcast_ref::<AgentError>() {
        Some(AgentError::NotFound(message)) => anyhow::anyhow!("{message}"),
        _ => error,
    }
}

/// Runs the control `segments` name, or answers `None` when the path is not one of them.
pub fn handle(
    sessions: &SessionManager,
    method: &Method,
    segments: &[&str],
    body: &Value,
) -> Option<anyhow::Result<()>> {
    match (method, segments) {
        (Method::Post, ["sessions", id, verb]) => match *verb {
            "reply" => Some(sessions.reply(id, body).map_err(refused_reply)),
            "interrupt" => Some(sessions.interrupt(id)),
            "take-over" => Some(sessions.take_over(id)),
            "hand-back" => Some(sessions.hand_back(id)),
            CANCEL_VERB => Some(sessions.cancel(id)),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/session_routes_tests.rs"]
mod tests;
