use serde::Serialize;

use aidp_agents::models::enums::session_event_kind::SessionEventKind;

/// The session event recorded when a free user message is sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserMessageEvent {
    pub kind: SessionEventKind,
    pub text: String,
    pub attachments: usize,
}
