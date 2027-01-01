use aidp_gateway_base::models::enums::dequeue_reason::DequeueReason;
use serde::Serialize;

/// The data of a `session.dequeued` event.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDequeued<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<&'a str>,
    pub project_id: &'a str,
    pub queue_id: &'a str,
    pub reason: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<&'a str>,
}

impl<'a> SessionDequeued<'a> {
    pub fn new(queue_id: &'a str, project_id: &'a str, reason: DequeueReason) -> Self {
        SessionDequeued {
            error: None,
            project_id,
            queue_id,
            reason: reason.as_str(),
            session_id: None,
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/bus_payloads_tests.rs"]
mod tests;
