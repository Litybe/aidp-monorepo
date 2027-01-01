//! Control routes of one session: `POST /api/sessions/:id/<verb>`.

use crate::sessions::SessionManager;
use aidp_gateway_base::models::constants::http_api::CANCEL_VERB;
use serde_json::Value;
use tiny_http::Method;

const SESSIONS_SEGMENT: &str = "sessions";
const REPLY_VERB: &str = "reply";
const INTERRUPT_VERB: &str = "interrupt";
const TAKE_OVER_VERB: &str = "take-over";
const HAND_BACK_VERB: &str = "hand-back";

/// Runs the control `segments` name, or answers `None` when the path is not one of them.
pub fn handle(
    sessions: &SessionManager,
    method: &Method,
    segments: &[&str],
    body: &Value,
) -> Option<anyhow::Result<()>> {
    match (method, segments) {
        (Method::Post, [SESSIONS_SEGMENT, id, verb]) => match *verb {
            REPLY_VERB => Some(sessions.reply(id, body)),
            INTERRUPT_VERB => Some(sessions.interrupt(id)),
            TAKE_OVER_VERB => Some(sessions.take_over(id)),
            HAND_BACK_VERB => Some(sessions.hand_back(id)),
            CANCEL_VERB => Some(sessions.cancel(id)),
            _ => None,
        },
        _ => None,
    }
}
